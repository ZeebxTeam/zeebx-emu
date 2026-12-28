//! `.qxm`: a model — a tree of nodes, the materials, and one mesh per material.
//!
//! The file, in the order the engine reads it:
//!
//! ```text
//! archive header                         12
//! QXModelResources                       the texture names, 24 bytes each
//! QXModel                                32   <- "base": the section sizes count from here
//! section sizes                          20
//! QXHierarchyNode × nodes                156 each, breadth first, the root first
//! QXHierarchyNodeMetaInfo × nodes        16 each, only when the model points to it
//! material pointers × materials          zeros
//! QXMaterial × materials                 68 each
//! per material with a mesh:  QXRenderMesh (80), group pointers (zeros), QXIndexArray × groups
//!                            (24 each), tangents (24 per vertex, bump meshes only)
//! per material with a mesh:  the geometry, in a block stamped "BIR\0"
//! ```
//!
//! A mesh is drawn **per group**, each group with the matrix of its own node. A group usually owns
//! a run of vertices of its own, but not always: 442 of the Z-Wheel's 33,881 vertices are used by
//! groups on different nodes, so a node per vertex cannot be baked.

use std::ops::Range;

use super::Error;
use super::reader::Reader;

/// The length of a texture name (`QX_MAX_FILENAME_LEN`).
const NAME_LEN: usize = 24;
const NODE_LEN: usize = 156;
const NODE_NAME_LEN: usize = 12;
const GROUP_LEN: usize = 24;
/// `QX_MESH_STAMP`, at the start of each mesh's geometry.
const MESH_STAMP: &[u8; 4] = b"BIR\0";
/// The vertex streams a mesh can point to, in the order of `m_vertexStreams`.
const STREAMS: usize = 6;

#[derive(Debug, Clone)]
pub struct Model {
    /// The textures the materials name, by index. The names do not always have the case of the
    /// file in the package (`Wheel_t.qxt` is `wheel_t.qxt` on disk): look them up ignoring it.
    pub textures: Vec<String>,
    /// The root first; a parent always comes before its children.
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
}

#[derive(Debug, Clone)]
pub struct Node {
    /// `None` for the root.
    pub parent: Option<usize>,
    pub children: Range<usize>,
    /// Where the node sits in its parent: the joint it turns around.
    pub translation: [f32; 3],
    /// The box around the geometry drawn with this node, in its own space.
    pub bounds: [[f32; 3]; 2],
    /// The last 12 characters of the node's name in Maya (`_L_shoulder`), when the model kept
    /// them. No Z-Wheel file does.
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Material {
    /// Indices into [`Model::textures`]: the colour map, the effect map (bump or second layer)
    /// and the gloss map.
    pub textures: [Option<usize>; 3],
    /// The colour of the vertices when the mesh has none of its own. Its alpha is zero in every
    /// Z-Wheel file, so it is not the material's opacity — that is [`Material::alpha`].
    pub ambient: [u8; 4],
    /// The glow of the materials marked [`Material::INCANDESCENT`]: 255 on the stage's light.
    pub incandescence: u8,
    pub alpha: u8,
    /// Added to the UVs. Material animations can move it.
    pub uv_bias: [f32; 2],
    /// `m_renderFlags`: [`Material::LIT`], [`Material::DIFFUSE`], [`Material::INCANDESCENT`]...
    pub render_flags: u32,
    /// `m_effectType`: none, bump, gloss or a layered texture. Always none in the Z-Wheel.
    pub effect: u32,
    pub mesh: Option<Mesh>,
}

impl Material {
    /// Receives lighting.
    pub const LIT: u32 = 0x1;
    pub const DIFFUSE: u32 = 0x10;
    pub const INCANDESCENT: u32 = 0x20;
    pub const GLOSS: u32 = 0x40;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    TriangleList,
    /// One strip per group, joined by repeated indices.
    TriangleStrip,
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub primitive: Primitive,
    /// In the space of the node of the group that draws them.
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    /// One or two sets. In the Z-Wheel a second set is a copy of the first.
    pub uvs: Vec<Vec<[f32; 2]>>,
    /// Assumed R, G, B, A: every known file has them all white.
    pub colors: Option<Vec<[u8; 4]>>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone)]
pub struct Group {
    /// The node whose matrix this group is drawn with.
    pub node: usize,
    /// Drawn without culling the back faces.
    pub double_sided: bool,
    /// Into the whole of the mesh's vertices.
    pub indices: Vec<u16>,
}

impl Mesh {
    /// The triangles of `group`, counter-clockwise from the front, in a right-handed space with Y
    /// up — 99.5% of the Z-Wheel's 40.9k triangles agree with their vertex normals.
    ///
    /// In a strip, every other triangle is turned back to keep the winding, and the degenerate
    /// triangles that join two strips are left out.
    pub fn triangles(&self, group: &Group) -> Vec<[u16; 3]> {
        let indices = &group.indices;
        match self.primitive {
            Primitive::TriangleList => indices
                .chunks_exact(3)
                .map(|triangle| [triangle[0], triangle[1], triangle[2]])
                .collect(),
            Primitive::TriangleStrip => indices
                .windows(3)
                .enumerate()
                .map(|(k, w)| match k % 2 {
                    0 => [w[0], w[1], w[2]],
                    _ => [w[1], w[0], w[2]],
                })
                .filter(|[a, b, c]| a != b && b != c && a != c)
                .collect(),
        }
    }
}

/// What a material's `QXRenderMesh` says about the geometry that comes later.
struct MeshHeader {
    vertices: usize,
    uv_sets: usize,
    primitive: Primitive,
    effect_elements: usize,
    streams: [bool; STREAMS],
    groups: Vec<(usize, bool, usize)>,
}

impl Model {
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::open(data, b"QXM\0")?;

        // QXModelResources: its size counts its own 12 bytes.
        let resources_at = reader.at;
        let resources_len = reader.u32()? as usize;
        let texture_count = reader.count(NAME_LEN)?;
        reader.pointer()?;
        let textures = (0..texture_count)
            .map(|_| Ok(c_string(reader.bytes(NAME_LEN)?)))
            .collect::<Result<Vec<_>, Error>>()?;
        if reader.at - resources_at != resources_len {
            return Err(Error::Invalid(format!(
                "texture list of {resources_len} bytes for {texture_count} names"
            )));
        }

        // QXModel and the section sizes.
        let base = reader.at;
        reader.skip(4)?; // m_flags: runtime state, 0x1011 in every file
        let material_count = reader.u16()? as usize;
        reader.skip(2)?;
        let node_count = reader.count(NODE_LEN)?;
        reader.pointer()?; // m_dMaterials
        reader.pointer()?; // m_pRoot
        let has_names = reader.pointer()?;
        reader.skip(8)?; // m_modelMemoryInfo, m_pExtension
        let _unknown = reader.u32()?; // zero in every file
        let total_len = reader.u32()? as usize;
        let hierarchy_len = reader.u32()? as usize;
        let materials_len = reader.u32()? as usize;
        let meshes_len = reader.u32()? as usize;
        if node_count == 0 {
            return Err(Error::Invalid("a model without nodes".into()));
        }
        if base + total_len != reader.len() {
            return Err(Error::Invalid(format!(
                "model of {total_len} bytes in a file of {}",
                reader.len() - base
            )));
        }

        let mut nodes = Vec::with_capacity(node_count);
        for index in 0..node_count {
            let first_child = reader.u32()? as usize;
            let parent = reader.u32()? as usize;
            let child_count = reader.u32()? as usize;
            let translation = reader.fixed3()?;
            // m_globalM (12) and m_localM (9): the engine recomputes the first and ignores the
            // second, which is the identity in every file.
            reader.skip(21 * 4)?;
            let bounds = [reader.fixed3()?, reader.fixed3()?];
            reader.skip(4 * 4 + 4 + 4)?; // m_sphereBound, m_distToCamera, m_flags
            // The first child is counted from the node itself, and the tree is breadth first:
            // a parent always comes before its children.
            let children = index + first_child..index + first_child + child_count;
            let parent = (index != 0).then_some(parent);
            if parent.is_some_and(|parent| parent >= index)
                || (child_count != 0 && (children.start <= index || children.end > node_count))
            {
                return Err(Error::Invalid(format!("node {index} is out of the tree")));
            }
            nodes.push(Node {
                parent,
                children,
                translation,
                bounds,
                name: None,
            });
        }
        if has_names {
            for node in &mut nodes {
                node.name = Some(c_string(reader.bytes(NODE_NAME_LEN)?));
                reader.skip(4)?; // QXString_Hash of the name
            }
        }
        if reader.at - base != hierarchy_len {
            return Err(Error::Invalid("the hierarchy does not end where the model says".into()));
        }

        let materials_at = reader.at;
        reader.pointer_array(material_count)?;
        let mut materials = Vec::with_capacity(material_count);
        let mut has_mesh = Vec::with_capacity(material_count);
        for index in 0..material_count {
            let _info = reader.u32()?; // bit 0: a copy of the material `info >> 1`
            let mut slots = [None; 3];
            for slot in &mut slots {
                let texture = reader.i32()?;
                *slot = match usize::try_from(texture) {
                    Ok(texture) if texture < textures.len() => Some(texture),
                    Ok(_) => {
                        return Err(Error::Invalid(format!(
                            "material {index} names texture {texture} of {}",
                            textures.len()
                        )));
                    }
                    Err(_) => None,
                };
            }
            has_mesh.push(reader.pointer()?);
            let ambient = reader.bytes(4)?.try_into().unwrap();
            let incandescence = reader.u8()?;
            let alpha = reader.u8()?;
            reader.skip(2)?;
            let uv_bias = [reader.fixed()?, reader.fixed()?];
            reader.skip(8 + 4)?; // m_uvGlossScale, m_flags
            let render_flags = reader.u32()?;
            let effect = reader.u32()?;
            reader.skip(12)?; // m_effectProperties, m_effectConstants, m_pExtension
            materials.push(Material {
                textures: slots,
                ambient,
                incandescence,
                alpha,
                uv_bias,
                render_flags,
                effect,
                mesh: None,
            });
        }
        if reader.at - materials_at != materials_len {
            return Err(Error::Invalid("the materials do not end where the model says".into()));
        }

        let meshes_at = reader.at;
        let mut headers = Vec::new();
        for (index, _) in has_mesh.iter().enumerate().filter(|(_, has)| **has) {
            headers.push((index, mesh_header(&mut reader, node_count)?));
        }
        if reader.at - meshes_at != meshes_len {
            return Err(Error::Invalid("the meshes do not end where the model says".into()));
        }

        for (index, header) in headers {
            materials[index].mesh = Some(geometry(&mut reader, header)?);
        }
        if reader.at != reader.len() {
            return Err(Error::Invalid(format!(
                "{} bytes after the last mesh",
                reader.len() - reader.at
            )));
        }
        Ok(Self {
            textures,
            nodes,
            materials,
        })
    }
}

/// A `QXRenderMesh` with its groups and, on bump meshes, the tangents (skipped).
fn mesh_header(reader: &mut Reader, node_count: usize) -> Result<MeshHeader, Error> {
    let group_count = reader.count(GROUP_LEN)?;
    let vertices = reader.u32()? as usize;
    let uv_sets = reader.u32()? as usize;
    let mesh_type = reader.u32()?;
    let effect_elements = reader.u32()? as usize;
    reader.pointer()?; // m_dRenderGroups
    let has_tangents = reader.pointer()?;
    let mut streams = [false; STREAMS];
    for stream in &mut streams {
        *stream = reader.pointer()?;
    }
    // The second set is the copy the engine makes in GL buffers: empty in a file.
    for _ in 0..STREAMS {
        reader.pointer()?;
    }
    reader.skip(4)?; // m_pExtension
    // 2 = the whole vertex array, 4 = GL buffers, 8 = dynamic effects: in no known file.
    let primitive = match mesh_type {
        0 => Primitive::TriangleList,
        1 => Primitive::TriangleStrip,
        _ => return Err(Error::Unsupported("QX mesh type other than a list or a strip")),
    };
    if !streams[0] {
        return Err(Error::Unsupported("QX mesh without positions"));
    }
    if uv_sets > 2 || vertices > usize::from(u16::MAX) + 1 {
        return Err(Error::Invalid(format!("mesh of {vertices} vertices and {uv_sets} UV sets")));
    }
    reader.pointer_array(group_count)?;
    let mut groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let node = reader.u32()? as usize;
        let _vertex_offset = reader.u32()?; // for the whole-array type only; zero
        let flags = reader.u32()?;
        let index_count = reader.u32()? as usize;
        reader.pointer()?;
        reader.pointer()?;
        if node >= node_count {
            return Err(Error::Invalid(format!("group on node {node} of {node_count}")));
        }
        groups.push((node, flags & 1 != 0, index_count));
    }
    if has_tangents {
        // QXTangentBasis: the tangent and the binormal, 16.16 each.
        reader.skip(vertices.saturating_mul(6 * 4))?;
    }
    Ok(MeshHeader {
        vertices,
        uv_sets,
        primitive,
        effect_elements,
        streams,
        groups,
    })
}

/// One mesh's `BIR` block: the indices of each group, then the vertex streams.
fn geometry(reader: &mut Reader, header: MeshHeader) -> Result<Mesh, Error> {
    let start = reader.at;
    if reader.bytes(4)? != MESH_STAMP {
        return Err(Error::Invalid(format!("no mesh at byte {start}")));
    }
    let len = reader.u32()? as usize;
    reader.pointer()?;
    reader.skip(4)?;
    let vertices = header.vertices;

    let mut groups = Vec::with_capacity(header.groups.len());
    for (node, double_sided, index_count) in header.groups {
        let indices: Vec<u16> = reader
            .bytes(index_count.saturating_mul(2))?
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        reader.align()?;
        if indices.iter().any(|&index| usize::from(index) >= vertices) {
            return Err(Error::Invalid(format!("an index past the mesh's {vertices} vertices")));
        }
        groups.push(Group {
            node,
            double_sided,
            indices,
        });
    }

    let positions = (0..vertices)
        .map(|_| reader.fixed3())
        .collect::<Result<_, _>>()?;
    let normals = match header.streams[1] {
        true => {
            let normals = reader
                .bytes(vertices * 6)?
                .chunks_exact(6)
                .map(|normal| {
                    let axis = |at: usize| {
                        f32::from(i16::from_le_bytes([normal[at], normal[at + 1]])) / 32767.0
                    };
                    [axis(0), axis(2), axis(4)]
                })
                .collect();
            reader.align()?;
            Some(normals)
        }
        false => None,
    };
    let uvs = match header.streams[2] {
        true => (0..header.uv_sets)
            .map(|_| {
                (0..vertices)
                    .map(|_| Ok([reader.fixed()?, reader.fixed()?]))
                    .collect::<Result<Vec<_>, Error>>()
            })
            .collect::<Result<_, _>>()?,
        false => Vec::new(),
    };
    let colors = match header.streams[3] {
        true => Some(
            reader
                .bytes(vertices * 4)?
                .chunks_exact(4)
                .map(|color| [color[0], color[1], color[2], color[3]])
                .collect(),
        ),
        false => None,
    };
    // The bump and gloss streams: read past, nothing in the Z-Wheel has them.
    for stream in [4, 5] {
        if header.streams[stream] {
            reader.skip(vertices.saturating_mul(header.effect_elements * 4))?;
        }
    }
    if reader.at - start != len {
        return Err(Error::Invalid(format!(
            "mesh at byte {start} has {} bytes, its header says {len}",
            reader.at - start
        )));
    }
    Ok(Mesh {
        primitive: header.primitive,
        positions,
        normals,
        uvs,
        colors,
        groups,
    })
}

/// A NUL-padded name.
fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    // Latin-1: each byte is the character of the same number.
    bytes[..end].iter().map(|&byte| char::from(byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(primitive: Primitive, indices: &[u16]) -> (Mesh, Group) {
        let group = Group {
            node: 0,
            double_sided: false,
            indices: indices.to_vec(),
        };
        let mesh = Mesh {
            primitive,
            positions: vec![[0.0; 3]; 8],
            normals: None,
            uvs: Vec::new(),
            colors: None,
            groups: vec![group.clone()],
        };
        (mesh, group)
    }

    #[test]
    fn a_strip_keeps_its_winding_and_drops_the_joins() {
        // Two strips joined by repeating 3 and 4: 0-1-2-3 | 4-5-6.
        let (mesh, group) = mesh(Primitive::TriangleStrip, &[0, 1, 2, 3, 3, 4, 4, 5, 6]);
        assert_eq!(mesh.triangles(&group), [[0, 1, 2], [2, 1, 3], [4, 5, 6]]);
    }

    #[test]
    fn a_list_is_taken_three_by_three() {
        let (mesh, group) = mesh(Primitive::TriangleList, &[0, 1, 2, 2, 1, 3, 7]);
        assert_eq!(mesh.triangles(&group), [[0, 1, 2], [2, 1, 3]]);
    }

    #[test]
    fn a_name_stops_at_the_first_nul() {
        assert_eq!(c_string(b"stang.qxt\0\0\0garbage"), "stang.qxt");
        assert_eq!(c_string(b"_L_shoulder\0"), "_L_shoulder");
    }
}
