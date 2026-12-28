//! Draws a QX scene — a model, its animation and its textures — into a texture, with OpenGL 3.3.
//!
//! The caller owns the context and makes it current around every call, the same contract as the
//! GPU rasterizer: the Qt frontends lend it their offscreen context, shared with Qt Quick's, so the
//! texture goes on screen without coming back to the CPU. Everything this binds is unbound before
//! returning, because the rasterizer shares that context and does not expect our state.
//!
//! **What is ours and not the Z-Wheel's.** The files say what the scene is, not how the Z-Wheel
//! frames and lights it: the camera, the lighting and the per-material GL state are in
//! `tectoy.mod`'s code and have not been traced yet. Until they are, this draws like the reference
//! renderer of the format notes, whose pictures were checked by eye: the texture times the vertex
//! colour and the material's alpha, a light from the viewer's side over both faces, no culling,
//! and a camera that orbits the centre of the model at rest.

use std::sync::Arc;

use glow::HasContext;

use super::{Model, Texture, pose};
use crate::video::qx::Animation;

const VERTEX_SHADER: &str = r#"#version 330 core
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec2 uv;
layout(location = 3) in vec4 color;
uniform mat4 world;
uniform mat4 view_projection;
uniform vec2 uv_bias;
out vec3 v_normal;
out vec2 v_uv;
out vec4 v_color;
void main() {
    // QX's world matrices turn row vectors; laid out column-major they turn column vectors the
    // same way, and the normal goes through the rotation part (orthonormal: no inverse needed).
    v_normal = mat3(world) * normal;
    v_uv = uv + uv_bias;
    v_color = color;
    gl_Position = view_projection * world * vec4(position, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 330 core
in vec3 v_normal;
in vec2 v_uv;
in vec4 v_color;
uniform sampler2D diffuse;
uniform bool textured;
uniform float material_alpha;
uniform vec3 light;
uniform bool opaque_pass;
out vec4 color;
void main() {
    vec4 texel = textured ? texture(diffuse, v_uv) : vec4(0.78, 0.78, 0.78, 1.0);
    vec4 base = texel * v_color;
    float alpha = base.a * material_alpha;
    // Each fragment goes in one of the two passes by its own alpha: the solid ones with depth,
    // the see-through ones blended over them. The reference renderer drops what is nearly
    // transparent: alpha-tested foliage and the edges of cut-out panels.
    if (opaque_pass ? alpha < 0.98 : (alpha >= 0.98 || alpha < 8.0 / 255.0)) discard;
    float lit = 0.45 + 0.55 * abs(dot(normalize(v_normal), light));
    // Premultiplied, which is what Qt Quick composites.
    color = vec4(base.rgb * lit * alpha, alpha);
}
"#;

/// Where the camera stands, around the centre of the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Turn about the vertical, in degrees.
    pub yaw: f32,
    /// Tilt, in degrees: positive looks down on the model.
    pub pitch: f32,
    /// 1 frames the model as the reference renderer did; larger comes closer.
    pub zoom: f32,
}

impl Default for Camera {
    /// The reference renderer's view.
    fn default() -> Self {
        Self {
            yaw: 20.0,
            pitch: 15.0,
            zoom: 1.0,
        }
    }
}

/// A scene uploaded to the GPU.
pub struct SceneRenderer {
    gl: Arc<glow::Context>,
    program: glow::Program,
    meshes: Vec<GpuMesh>,
    textures: Vec<Option<glow::Texture>>,
    model: Model,
    animation: Option<Animation>,
    /// The centre and the radius of the model at rest, which the camera orbits.
    center: [f32; 3],
    radius: f32,
    target: Option<Target>,
}

struct GpuMesh {
    vertex_array: glow::VertexArray,
    buffers: Vec<glow::Buffer>,
    material: usize,
    /// Per group: its node, its index buffer's offset in bytes and its index count.
    groups: Vec<(usize, i32, i32)>,
    /// Has a colour stream; white otherwise.
    colored: bool,
}

/// The picture: drawn multisampled, then resolved into the texture that goes on screen.
struct Target {
    size: (i32, i32),
    multisampled: glow::Framebuffer,
    color: glow::Renderbuffer,
    depth: glow::Renderbuffer,
    resolved: glow::Framebuffer,
    texture: glow::Texture,
}

impl SceneRenderer {
    /// Uploads `model` and its textures. `textures` is in the order of [`Model::textures`]; a
    /// texture that could not be read draws its materials untextured.
    ///
    /// # Safety
    /// `gl` must be current on this thread, and stay the context of every later call.
    pub unsafe fn new(
        gl: Arc<glow::Context>,
        model: Model,
        animation: Option<Animation>,
        textures: Vec<Option<Texture>>,
    ) -> Result<Self, String> {
        let program = unsafe { link(&gl)? };
        let textures = textures
            .iter()
            .map(|texture| texture.as_ref().and_then(|texture| unsafe { upload_texture(&gl, texture) }))
            .collect::<Vec<_>>();
        let mut meshes = Vec::new();
        for (index, material) in model.materials.iter().enumerate() {
            let Some(mesh) = &material.mesh else { continue };
            meshes.push(unsafe { upload_mesh(&gl, mesh, index)? });
        }
        unsafe { gl.bind_vertex_array(None) };
        let (center, radius) = bounds(&model);
        Ok(Self {
            gl,
            program,
            meshes,
            textures,
            model,
            animation,
            center,
            radius,
            target: None,
        })
    }

    /// The animation's frames; 1 for a model at rest.
    pub fn frames(&self) -> usize {
        self.animation.as_ref().map_or(1, |animation| animation.frames().max(1))
    }

    /// Draws `frame` (wrapped around the animation) at `size` pixels and returns the texture
    /// holding it: `RGBA8`, premultiplied, the first row at the **top** — ready for a Qt Quick
    /// texture node, which samples it that way. The name changes when `size` does.
    ///
    /// # Safety
    /// The context given to [`SceneRenderer::new`] must be current.
    pub unsafe fn render(&mut self, frame: usize, size: (i32, i32), camera: Camera) -> Option<glow::Texture> {
        let gl = Arc::clone(&self.gl);
        let size = (size.0.clamp(1, 4096), size.1.clamp(1, 4096));
        if self.target.as_ref().is_none_or(|target| target.size != size) {
            if let Some(old) = self.target.take() {
                unsafe { old.delete(&gl) };
            }
            self.target = Some(unsafe { Target::new(&gl, size)? });
        }
        let target = self.target.as_ref()?;
        let frame = frame % self.frames();
        let world = pose(&self.model, self.animation.as_ref().map(|animation| (animation, frame)));
        let view_projection = self.view_projection(size, camera);

        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.multisampled));
            gl.viewport(0, 0, size.0, size.1);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.program));
            let uniform = |name: &str| gl.get_uniform_location(self.program, name);
            gl.uniform_matrix_4_f32_slice(uniform("view_projection").as_ref(), false, &view_projection);
            gl.uniform_1_i32(uniform("diffuse").as_ref(), 0);
            // From the viewer's side, as the reference renderer lit it.
            let light = normalize([0.3, 0.5, 0.8]);
            gl.uniform_3_f32(uniform("light").as_ref(), light[0], light[1], light[2]);
            gl.active_texture(glow::TEXTURE0);

            // Every mesh twice: its solid fragments with depth, then its see-through ones blended
            // over everything solid without writing depth.
            //
            // **Not by the material.** Deciding per material sent all of Resident Evil 4's Leon
            // to the blended pass — his texture carries `TRANSLUCENCY` — and
            // without depth his back faces, drawn last, covered the front: he came out inside
            // out. The reference renderer decides per pixel, and so does this.
            for opaque in [true, false] {
                gl.uniform_1_i32(uniform("opaque_pass").as_ref(), i32::from(opaque));
                if !opaque {
                    gl.enable(glow::BLEND);
                    gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);
                }
                for mesh in &self.meshes {
                    let material = &self.model.materials[mesh.material];
                    let texture = material.textures[0].and_then(|slot| self.textures.get(slot).copied().flatten());
                    gl.bind_texture(glow::TEXTURE_2D, texture);
                    gl.uniform_1_i32(uniform("textured").as_ref(), i32::from(texture.is_some()));
                    gl.uniform_1_f32(uniform("material_alpha").as_ref(), f32::from(material.alpha) / 255.0);
                    gl.uniform_2_f32(uniform("uv_bias").as_ref(), material.uv_bias[0], material.uv_bias[1]);
                    gl.bind_vertex_array(Some(mesh.vertex_array));
                    if !mesh.colored {
                        // White where the mesh has no colours. A constant attribute is context
                        // state, which the rasterizer sharing the context may have changed.
                        gl.vertex_attrib_4_f32(3, 1.0, 1.0, 1.0, 1.0);
                    }
                    for &(node, offset, count) in &mesh.groups {
                        let matrix = world[node].to_column_major();
                        gl.uniform_matrix_4_f32_slice(uniform("world").as_ref(), false, &matrix);
                        gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_INT, offset);
                    }
                }
            }

            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.multisampled));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(target.resolved));
            gl.blit_framebuffer(0, 0, size.0, size.1, 0, 0, size.0, size.1, glow::COLOR_BUFFER_BIT, glow::NEAREST);

            // Left as the rasterizer expects to find the context.
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.use_program(None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            // The texture is read by Qt Quick's context: what was drawn must reach the GPU first.
            gl.flush();
        }
        Some(target.texture)
    }

    /// Perspective from the reference renderer — 50° vertically, the camera at 2.6 radii from
    /// the centre — upside down: a Qt Quick node shows a GL texture with its first row at the
    /// top, and GL draws the first row at the bottom.
    fn view_projection(&self, (width, height): (i32, i32), camera: Camera) -> [f32; 16] {
        let distance = self.radius * 2.6 / camera.zoom.max(0.05);
        let (yaw, pitch) = (camera.yaw.to_radians(), camera.pitch.to_radians());
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let [x0, y0, z0] = self.center;
        // world → view, column vectors: translate by -centre, yaw about Y, pitch about X, then
        // back off along -Z. As rows of the 3×3 rotation:
        // x' = cy·x - sy·z;  y' = cp·y - sp·(sy·x + cy·z);  z' = sp·y + cp·(sy·x + cy·z)
        let rotation = [[cy, 0.0, -sy], [-sp * sy, cp, -sp * cy], [cp * sy, sp, cp * cy]];
        let translation = [0, 1, 2].map(|row| {
            -(rotation[row][0] * x0 + rotation[row][1] * y0 + rotation[row][2] * z0)
                - if row == 2 { distance } else { 0.0 }
        });
        let near = (distance - self.radius * 4.0).max(self.radius * 0.02);
        let far = distance + self.radius * 4.0;
        let focal = 1.0 / 25f32.to_radians().tan();
        let aspect = width as f32 / height.max(1) as f32;
        let projection = [
            [focal / aspect, 0.0, 0.0, 0.0],
            // Negated: the picture comes out with its first row at the top.
            [0.0, -focal, 0.0, 0.0],
            [0.0, 0.0, (far + near) / (near - far), 2.0 * far * near / (near - far)],
            [0.0, 0.0, -1.0, 0.0],
        ];
        let view = [
            [rotation[0][0], rotation[0][1], rotation[0][2], translation[0]],
            [rotation[1][0], rotation[1][1], rotation[1][2], translation[1]],
            [rotation[2][0], rotation[2][1], rotation[2][2], translation[2]],
            [0.0, 0.0, 0.0, 1.0],
        ];
        // projection · view, written out column-major.
        let mut out = [0.0; 16];
        for column in 0..4 {
            for row in 0..4 {
                out[column * 4 + row] = (0..4).map(|k| projection[row][k] * view[k][column]).sum();
            }
        }
        out
    }
}

impl Drop for SceneRenderer {
    /// Frees what was uploaded. The context must be current, as for every other call: whoever
    /// drops the renderer makes it so.
    fn drop(&mut self) {
        let gl = Arc::clone(&self.gl);
        unsafe {
            if let Some(target) = self.target.take() {
                target.delete(&gl);
            }
            for mesh in self.meshes.drain(..) {
                gl.delete_vertex_array(mesh.vertex_array);
                for buffer in mesh.buffers {
                    gl.delete_buffer(buffer);
                }
            }
            for texture in self.textures.drain(..).flatten() {
                gl.delete_texture(texture);
            }
            gl.delete_program(self.program);
        }
    }
}

impl Target {
    unsafe fn new(gl: &glow::Context, (width, height): (i32, i32)) -> Option<Self> {
        unsafe {
            let max_samples = gl.get_parameter_i32(glow::MAX_SAMPLES);
            let samples = 4.min(max_samples.max(0));
            let color = gl.create_renderbuffer().ok()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(color));
            gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::RGBA8, width, height);
            let depth = gl.create_renderbuffer().ok()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::DEPTH_COMPONENT24, width, height);
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            let multisampled = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(multisampled));
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(color));
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
            let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;

            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.bind_texture(glow::TEXTURE_2D, None);
            let resolved = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(resolved));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let complete = complete
                && gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let target = Self {
                size: (width, height),
                multisampled,
                color,
                depth,
                resolved,
                texture,
            };
            if !complete {
                target.delete(gl);
                return None;
            }
            Some(target)
        }
    }

    unsafe fn delete(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.multisampled);
            gl.delete_framebuffer(self.resolved);
            gl.delete_renderbuffer(self.color);
            gl.delete_renderbuffer(self.depth);
            gl.delete_texture(self.texture);
        }
    }
}

unsafe fn link(gl: &glow::Context) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::new();
        for (kind, source) in [(glow::VERTEX_SHADER, VERTEX_SHADER), (glow::FRAGMENT_SHADER, FRAGMENT_SHADER)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let log = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                return Err(format!("QX shader: {log}"));
            }
            gl.attach_shader(program, shader);
            shaders.push(shader);
        }
        gl.link_program(program);
        for shader in shaders {
            gl.detach_shader(program, shader);
            gl.delete_shader(shader);
        }
        if !gl.get_program_link_status(program) {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(format!("QX program: {log}"));
        }
        Ok(program)
    }
}

/// The largest level, with its mip chain made by the driver, filtered and wrapped as its flags
/// say.
unsafe fn upload_texture(gl: &glow::Context, texture: &Texture) -> Option<glow::Texture> {
    let rgba = texture.rgba(0)?;
    unsafe {
        let name = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(name));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            texture.width() as i32,
            texture.height() as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&rgba)),
        );
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.generate_mipmap(glow::TEXTURE_2D);
        let nearest = texture.flags & Texture::NEAREST != 0;
        let (min, mag) = match nearest {
            true => (glow::NEAREST_MIPMAP_NEAREST, glow::NEAREST),
            false => (glow::LINEAR_MIPMAP_LINEAR, glow::LINEAR),
        };
        let wrap = match texture.flags & Texture::CLAMP != 0 {
            true => glow::CLAMP_TO_EDGE,
            false => glow::REPEAT,
        };
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, mag as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, wrap as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap as i32);
        gl.bind_texture(glow::TEXTURE_2D, None);
        Some(name)
    }
}

/// One vertex array per mesh — position, normal, first UV set, colour — and the triangles of
/// all its groups, as lists, in one index buffer.
unsafe fn upload_mesh(
    gl: &glow::Context,
    mesh: &super::Mesh,
    material: usize,
) -> Result<GpuMesh, String> {
    let floats = |values: &mut dyn Iterator<Item = f32>| -> Vec<u8> {
        values.flat_map(f32::to_le_bytes).collect()
    };
    let vertices = mesh.positions.len();
    let positions = floats(&mut mesh.positions.iter().flatten().copied());
    let normals = match &mesh.normals {
        Some(normals) => floats(&mut normals.iter().flatten().copied()),
        None => floats(&mut std::iter::repeat_n([0.0f32, 0.0, 1.0], vertices).flatten()),
    };
    let uvs = match mesh.uvs.first() {
        Some(set) => floats(&mut set.iter().flatten().copied()),
        None => floats(&mut std::iter::repeat_n(0.0f32, vertices * 2)),
    };
    let mut indices = Vec::new();
    let mut groups = Vec::new();
    for group in &mesh.groups {
        let start = indices.len();
        indices.extend(mesh.triangles(group).into_iter().flatten().map(u32::from));
        if indices.len() > start {
            groups.push((group.node, (start * 4) as i32, (indices.len() - start) as i32));
        }
    }
    let indices: Vec<u8> = indices.iter().flat_map(|index| index.to_le_bytes()).collect();

    unsafe {
        let vertex_array = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vertex_array));
        let mut buffers = Vec::new();
        for (location, components, data) in [(0, 3, &positions), (1, 3, &normals), (2, 2, &uvs)] {
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, data, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(location);
            gl.vertex_attrib_pointer_f32(location, components, glow::FLOAT, false, 0, 0);
            buffers.push(buffer);
        }
        match &mesh.colors {
            Some(colors) => {
                let data: Vec<u8> = colors.iter().flatten().copied().collect();
                let buffer = gl.create_buffer()?;
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STATIC_DRAW);
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 4, glow::UNSIGNED_BYTE, true, 0, 0);
                buffers.push(buffer);
            }
            None => gl.disable_vertex_attrib_array(3),
        }
        let index_buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(index_buffer));
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &indices, glow::STATIC_DRAW);
        buffers.push(index_buffer);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
        Ok(GpuMesh {
            vertex_array,
            buffers,
            material,
            groups,
            colored: mesh.colors.is_some(),
        })
    }
}

/// The centre and radius the camera frames: the model at rest, without the farthest 3% of the
/// vertices on each side — the reference renderer's rule, which keeps a stray floor plane or a
/// tiny dummy far away from deciding the framing.
fn bounds(model: &Model) -> ([f32; 3], f32) {
    let world = pose(model, None);
    let mut axes: [Vec<f32>; 3] = Default::default();
    for mesh in model.materials.iter().filter_map(|material| material.mesh.as_ref()) {
        for group in &mesh.groups {
            for &index in &group.indices {
                let point = world[group.node].apply(mesh.positions[usize::from(index)]);
                for axis in 0..3 {
                    axes[axis].push(point[axis]);
                }
            }
        }
    }
    if axes[0].is_empty() {
        return ([0.0; 3], 1.0);
    }
    let mut low = [0.0; 3];
    let mut high = [0.0; 3];
    for axis in 0..3 {
        let values = &mut axes[axis];
        values.sort_by(f32::total_cmp);
        let count = values.len();
        low[axis] = values[count * 3 / 100];
        high[axis] = values[(count * 97 / 100).saturating_sub(1).max(count * 3 / 100)];
    }
    let center = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
    let radius = ((0..3).map(|axis| (high[axis] - low[axis]).powi(2)).sum::<f32>()).sqrt() / 2.0;
    (center, radius.max(1e-6))
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|value| value / length)
}

/// Draws a real slide to a PNG, to look at:
/// `ZEEBX_Z_WHEEL=<folder> ZEEBX_QX_SLIDE=50083 ZEEBX_QX_FRAME=40 ZEEBX_QX_OUT=slide.png
/// cargo test --release --lib qx::render -- --ignored`. The folder is the loose package.
#[cfg(all(test, feature = "gpu"))]
mod real_render {
    use super::*;

    #[test]
    #[ignore]
    fn a_real_slide_draws_to_a_png() {
        let root = std::path::PathBuf::from(std::env::var("ZEEBX_Z_WHEEL").expect("ZEEBX_Z_WHEEL"));
        let slide = std::env::var("ZEEBX_QX_SLIDE").unwrap_or_else(|_| "50083".into());
        let frame: usize = std::env::var("ZEEBX_QX_FRAME").ok().and_then(|f| f.parse().ok()).unwrap_or(40);
        // A tool for looking, not a check: without somewhere to write, there is nothing to do.
        let Ok(out) = std::env::var("ZEEBX_QX_OUT") else {
            return;
        };
        let find = |dir: &std::path::Path, name: &str| -> Option<std::path::PathBuf> {
            std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
                p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
            })
        };
        let module = std::fs::read_dir(root.join("mod")).unwrap().flatten().next().unwrap().path();
        let (folder, model_name, anim_name) = match slide.as_str() {
            "stage" => (module.clone(), "stage_top_model.qxm", "stage_top_anim.qxa"),
            _ => (module.join("assets/stage_slides").join(&slide), "slidemodel.qxm", "slideanim.qxa"),
        };
        let model = Model::parse(&std::fs::read(find(&folder, model_name).unwrap()).unwrap()).unwrap();
        let animation = Animation::parse(&std::fs::read(find(&folder, anim_name).unwrap()).unwrap()).unwrap();
        let textures = model
            .textures
            .iter()
            .map(|name| Texture::parse(&std::fs::read(find(&folder, name)?).ok()?).ok())
            .collect();

        // Windows without an EGL (ANGLE) has no offscreen context of ours: there, the HTPC is
        // where the renderer is seen.
        let context = match crate::video::context::GlContext::create() {
            Ok(context) => context,
            Err(error) => return eprintln!("no offscreen GL context: {error}"),
        };
        let gl = Arc::clone(&context.gl);
        let (width, height) = (640, 480);
        let mut renderer = unsafe { SceneRenderer::new(Arc::clone(&gl), model, Some(animation), textures) }.unwrap();
        let texture = unsafe { renderer.render(frame, (width, height), Camera::default()) }.expect("rendered");
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let framebuffer = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            gl.read_pixels(0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(framebuffer);
        }
        drop(renderer);
        // read_pixels gives the first row first, which is the top of the picture (see `render`).
        // Over a dark background, as a theme would show it.
        for pixel in pixels.chunks_exact_mut(4) {
            let alpha = u32::from(pixel[3]);
            for (channel, background) in pixel[..3].iter_mut().zip([0x30u32, 0x30, 0x38]) {
                *channel = (u32::from(*channel) + background * (255 - alpha) / 255).min(255) as u8;
            }
            pixel[3] = 255;
        }
        let file = std::fs::File::create(&out).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        let covered = pixels.chunks_exact(4).filter(|p| p[..3] != [0x30, 0x30, 0x38]).count();
        println!("{covered} pixels drawn");
        assert!(covered > 1000);
    }
}
