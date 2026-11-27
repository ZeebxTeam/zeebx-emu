//! `.qxa`: an animation of a model's nodes, every frame already worked out.
//!
//! ```text
//! archive header                              12
//! QXAnimation                                 64
//! material animation pointers                 zeros
//! QXAnimNode × the model's nodes              16 each: which stream moves the node
//! rotation index  [frame][stream]             u16
//! translation index [frame][stream]           u16, then aligned
//! data: quaternions (x, y, z, w), then translations (x, y, z), all 16.16
//! QXMaterialAnim × material animations        each followed by its own tracks
//! ```
//!
//! There is no interpolation: the engine steps a whole frame at a time, and every frame of every
//! stream has its own key — the indices are what keeps the file small, repeated keys sharing one
//! entry (in the stage's animation, frames 24 to 30 all point back to quaternion 0). The frame
//! rate is not in the file: the SDK's samples move one frame per tick of the application.

use super::Error;
use super::reader::Reader;

const NODE_LEN: usize = 16;
const QUATERNION_LEN: usize = 16;
const TRANSLATION_LEN: usize = 12;
/// `QXAnimation.m_flags`: quaternions packed in 4 bytes (`QXFQuaternion_DeCompress`).
const COMPRESSED: u32 = 0x1;

#[derive(Debug, Clone)]
pub struct Animation {
    frames: usize,
    streams: usize,
    /// The stream that moves each node of the model, by node index.
    node_streams: Vec<Option<usize>>,
    /// `[frame][stream]`, rotations first and translations after.
    rotation_index: Vec<u16>,
    translation_index: Vec<u16>,
    rotations: Vec<[f32; 4]>,
    translations: Vec<[f32; 3]>,
    pub materials: Vec<MaterialAnimation>,
}

/// A node's movement at one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    /// `x, y, z, w`, unit length. Two frames in a row may have opposite signs for the same turn;
    /// whoever interpolates must take the short way.
    pub rotation: [f32; 4],
    /// **Added** to the node's own translation, not in place of it: at frame 0 it is zero for
    /// almost every node.
    pub translation: [f32; 3],
}

/// The tracks that change a material over time. None of the Z-Wheel's files has one; the SDK's
/// samples do, and what each track's values mean was not checked against a render.
#[derive(Debug, Clone)]
pub struct MaterialAnimation {
    pub material: usize,
    pub tracks: Vec<MaterialTrack>,
}

#[derive(Debug, Clone)]
pub struct MaterialTrack {
    /// 1 ambient colour, 2 incandescence, 3 alpha, 4 UV bias.
    pub kind: u32,
    /// Per key: the frame (high half) and where its value starts in `data` (low half).
    pub keys: Vec<u32>,
    pub data: Vec<u8>,
}

impl Animation {
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::open(data, b"QXA\0")?;
        let frames = reader.u32()? as usize;
        let streams = reader.u32()? as usize;
        let node_count = reader.count(NODE_LEN)?;
        let data_len = reader.u32()? as usize;
        let translations_at = reader.u32()? as usize;
        let flags = reader.u32()?;
        for _ in 0..3 {
            reader.pointer()?; // m_pRoot, m_pIndexTables, m_pAnimData
        }
        let material_count = reader.count(4)?;
        reader.pointer()?;
        let cameras = reader.u32()?;
        reader.pointer()?;
        let node_flags_len = reader.u32()?;
        reader.pointer()?;
        reader.skip(4)?; // m_pExtension
        // Cameras, visibility keys and packed quaternions exist in the headers and in no file.
        if cameras != 0 {
            return Err(Error::Unsupported("QX animation with cameras"));
        }
        if node_flags_len != 0 {
            return Err(Error::Unsupported("QX animation with node visibility keys"));
        }
        if flags & COMPRESSED != 0 {
            return Err(Error::Unsupported("QX animation with packed quaternions"));
        }
        if translations_at > data_len
            || translations_at % QUATERNION_LEN != 0
            || (data_len - translations_at) % TRANSLATION_LEN != 0
        {
            return Err(Error::Invalid(format!(
                "animation data of {data_len} bytes with translations at {translations_at}"
            )));
        }

        reader.pointer_array(material_count)?;
        let mut node_streams = Vec::with_capacity(node_count);
        for index in 0..node_count {
            let stream = reader.i32()?;
            reader.skip(12)?; // visibility key count and offset, child count
            node_streams.push(match usize::try_from(stream) {
                Ok(stream) if stream < streams => Some(stream),
                Ok(_) => {
                    return Err(Error::Invalid(format!(
                        "node {index} on stream {stream} of {streams}"
                    )));
                }
                Err(_) => None,
            });
        }

        let keys = frames
            .checked_mul(streams)
            .filter(|keys| keys.saturating_mul(4) <= reader.len())
            .ok_or_else(|| Error::Invalid(format!("{frames} frames of {streams} streams")))?;
        let indices = |reader: &mut Reader| -> Result<Vec<u16>, Error> {
            Ok(reader
                .bytes(keys * 2)?
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect())
        };
        let rotation_index = indices(&mut reader)?;
        let translation_index = indices(&mut reader)?;
        reader.align()?;

        let rotations: Vec<[f32; 4]> = (0..translations_at / QUATERNION_LEN)
            .map(|_| Ok([reader.fixed()?, reader.fixed()?, reader.fixed()?, reader.fixed()?]))
            .collect::<Result<_, Error>>()?;
        let translations: Vec<[f32; 3]> = (0..(data_len - translations_at) / TRANSLATION_LEN)
            .map(|_| reader.fixed3())
            .collect::<Result<_, _>>()?;
        reader.align()?;
        if rotation_index.iter().any(|&index| usize::from(index) >= rotations.len())
            || translation_index.iter().any(|&index| usize::from(index) >= translations.len())
        {
            return Err(Error::Invalid("a key past the animation's data".into()));
        }

        let mut materials = Vec::with_capacity(material_count);
        for _ in 0..material_count {
            let material = reader.u32()? as usize;
            let track_count = reader.count(20)?;
            reader.skip(8 * 4 + 4)?; // the track pointers and m_pExtension
            let mut tracks = Vec::with_capacity(track_count);
            for _ in 0..track_count {
                let key_count = reader.count(4)?;
                let kind = reader.u32()?;
                reader.pointer()?;
                reader.pointer()?;
                reader.skip(4)?; // flags
                let keys = (0..key_count).map(|_| reader.u32()).collect::<Result<_, _>>()?;
                let value_len = match kind {
                    1 => 4,
                    2 | 3 => 1,
                    4 => 8,
                    _ => return Err(Error::Invalid(format!("material track of kind {kind}"))),
                };
                let data = reader.bytes(key_count * value_len)?.to_vec();
                reader.align()?;
                tracks.push(MaterialTrack { kind, keys, data });
            }
            materials.push(MaterialAnimation { material, tracks });
        }
        if reader.at != reader.len() {
            return Err(Error::Invalid(format!(
                "{} bytes after the animation",
                reader.len() - reader.at
            )));
        }
        Ok(Self {
            frames,
            streams,
            node_streams,
            rotation_index,
            translation_index,
            rotations,
            translations,
            materials,
        })
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    /// The nodes of the model it was made for. It must be the model's own count: the animation
    /// addresses the nodes by index.
    pub fn nodes(&self) -> usize {
        self.node_streams.len()
    }

    /// How node `node` is moved at `frame`, or `None` when the animation does not move it (or
    /// `frame` is past the end).
    ///
    /// The tables are frame-major, as `QXAnimation_GetHierarchyKeyFrameFromNodeID` reads them:
    /// stream-major gives a jittering animation.
    pub fn key(&self, node: usize, frame: usize) -> Option<Key> {
        let stream = (*self.node_streams.get(node)?)?;
        if frame >= self.frames {
            return None;
        }
        let at = frame * self.streams + stream;
        Some(Key {
            rotation: self.rotations[usize::from(self.rotation_index[at])],
            translation: self.translations[usize::from(self.translation_index[at])],
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A `.qxa` moving `streams` of `nodes`, with one frame per entry of `frames`: each frame is
    /// one `(quaternion, translation)` per stream, written as keys of their own.
    pub fn file(node_streams: &[i32], frames: &[Vec<([f32; 4], [f32; 3])>]) -> Vec<u8> {
        let streams = frames.first().map_or(0, Vec::len);
        let keys: Vec<_> = frames.iter().flatten().collect();
        let fixed = |value: f32| ((value * 65536.0).round() as i32).to_le_bytes();
        let data_len = keys.len() * (16 + 12);
        let mut data = b"QX\0\0QXA\0".to_vec();
        let header = [
            0x0124_0028,
            frames.len() as u32,
            streams as u32,
            node_streams.len() as u32,
            data_len as u32,
            (keys.len() * 16) as u32,
            0,
            u32::from_le_bytes(*b"PTRD"),
            u32::from_le_bytes(*b"PTRD"),
            u32::from_le_bytes(*b"PTRD"),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        for word in header {
            data.extend_from_slice(&word.to_le_bytes());
        }
        for &stream in node_streams {
            for word in [stream, -1, 0, 0] {
                data.extend_from_slice(&word.to_le_bytes());
            }
        }
        // Key k of the flattened list is both its rotation and its translation.
        for _ in 0..2 {
            for key in 0..keys.len() {
                data.extend_from_slice(&(key as u16).to_le_bytes());
            }
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        for (rotation, _) in &keys {
            rotation.iter().for_each(|&value| data.extend_from_slice(&fixed(value)));
        }
        for (_, translation) in &keys {
            translation.iter().for_each(|&value| data.extend_from_slice(&fixed(value)));
        }
        data
    }

    #[test]
    fn a_key_is_found_frame_major() {
        let identity = [0.0, 0.0, 0.0, 1.0];
        let frames = vec![
            vec![(identity, [1.0, 0.0, 0.0]), (identity, [2.0, 0.0, 0.0])],
            vec![(identity, [3.0, 0.0, 0.0]), ([0.0, 0.0, 1.0, 0.0], [4.0, 0.0, 0.0])],
        ];
        // Node 0 still, node 1 on stream 1, node 2 on stream 0: streams are not in node order.
        let animation = Animation::parse(&file(&[-1, 1, 0], &frames)).unwrap();
        assert_eq!((animation.frames(), animation.nodes()), (2, 3));
        assert_eq!(animation.key(0, 0), None);
        assert_eq!(animation.key(2, 1).unwrap().translation, [3.0, 0.0, 0.0]);
        let key = animation.key(1, 1).unwrap();
        assert_eq!(key.translation, [4.0, 0.0, 0.0]);
        assert_eq!(key.rotation, [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(animation.key(1, 2), None);
    }

    #[test]
    fn a_stream_past_the_count_is_refused() {
        let frames = vec![vec![([0.0, 0.0, 0.0, 1.0], [0.0; 3])]];
        assert!(matches!(Animation::parse(&file(&[1], &frames)), Err(Error::Invalid(_))));
    }
}
