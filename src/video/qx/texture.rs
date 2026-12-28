//! `.qxt`: a texture and its mip levels.

use super::Error;
use super::reader::Reader;

/// How the texels are stored. Only the formats that occur in a known file are read; the SDK also
/// defines 16-bit and paletted ones, which no file uses and which were never checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `R8G8B8`: three bytes per texel, rows with no padding (a 2×2 level is 12 bytes).
    Rgb8,
    /// `R8G8B8A8`, in that byte order.
    Rgba8,
    /// ATITC colour only (`GL_ATC_RGB_AMD`): 8-byte blocks of 4×4.
    AtcRgb,
    /// ATITC with explicit 4-bit alpha (`GL_ATC_RGBA_EXPLICIT_ALPHA_AMD`): 16-byte blocks, the
    /// alpha half first. Decoded as interpolated alpha, `bg2.qxt`'s mask comes out noisy; as
    /// explicit, clean.
    AtcExplicitAlpha,
}

impl Format {
    fn from_id(id: u32) -> Result<Self, Error> {
        Ok(match id {
            0x1 => Self::Rgb8,
            0x2 => Self::Rgba8,
            0xc => Self::AtcRgb,
            0xd => Self::AtcExplicitAlpha,
            0x3..=0x5 => return Err(Error::Unsupported("16-bit QX texture")),
            0x6..=0xb => return Err(Error::Unsupported("paletted QX texture")),
            _ => return Err(Error::Invalid(format!("QX texture format {id:#x}"))),
        })
    }

    /// The bytes of one level. A compressed level smaller than 4×4 still takes a whole block:
    /// with that rule the mip chains of every known file end exactly where the file does.
    fn level_len(self, width: usize, height: usize) -> usize {
        let blocks = width.div_ceil(4) * height.div_ceil(4);
        match self {
            Self::Rgb8 => width * height * 3,
            Self::Rgba8 => width * height * 4,
            Self::AtcRgb => blocks * 8,
            Self::AtcExplicitAlpha => blocks * 16,
        }
    }

    pub fn has_alpha(self) -> bool {
        matches!(self, Self::Rgba8 | Self::AtcExplicitAlpha)
    }
}

/// One mip level, as stored.
#[derive(Debug, Clone)]
pub struct Level {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Texture {
    pub format: Format,
    /// `m_imgFlags`. See the `ALPHA_TEST`, `BLEND`... constants.
    pub flags: u32,
    /// The largest first. Only one when the file has no mip chain.
    pub levels: Vec<Level>,
}

impl Texture {
    /// `QX_TEXTURE_ALPHA_CUTOFF`: drawn with the alpha test.
    pub const ALPHA_TEST: u32 = 0x10;
    /// `QX_TEXTURE_TRANSLUCENCY`: drawn blended.
    pub const BLEND: u32 = 0x20;
    /// `QX_TEXTURE_FILTER_NEAREST`; linear without it.
    pub const NEAREST: u32 = 0x100;
    /// `QX_TEXTURE_WRAP_CLAMP`; repeat without it.
    pub const CLAMP: u32 = 0x1000;
    /// `QX_TEXTURE_MIPMAPS_PRESENT`.
    pub const MIPMAPS: u32 = 0x1_0000;
    /// `QX_TEXTURE_IS_NORMALMAP`: not a picture, a bump map's normals.
    pub const NORMAL_MAP: u32 = 0x4_0000;

    /// Reads a `.qxt`.
    ///
    /// The header after the archive's is `struct QXTexture`: width, height, format, the GL name
    /// (zero), the pixel pointer (zero, **even though the pixels follow**), the flags and an
    /// extension pointer. 40 bytes, then the levels from the largest down to 1×1.
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::open(data, b"QXT\0")?;
        let width = reader.u32()? as usize;
        let height = reader.u32()? as usize;
        let format = Format::from_id(reader.u32()?)?;
        reader.skip(8)?; // m_loadedID, m_pImgData
        let flags = reader.u32()?;
        reader.skip(4)?; // m_pExtension
        // 4096² is twice the largest a Zeebo can upload: anything above it is a damaged header.
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(Error::Invalid(format!("QX texture of {width}×{height}")));
        }
        let mut levels = Vec::new();
        let (mut level_width, mut level_height) = (width, height);
        loop {
            let len = format.level_len(level_width, level_height);
            levels.push(Level {
                width: level_width,
                height: level_height,
                data: reader.bytes(len)?.to_vec(),
            });
            if flags & Self::MIPMAPS == 0 || (level_width == 1 && level_height == 1) {
                break;
            }
            level_width = (level_width / 2).max(1);
            level_height = (level_height / 2).max(1);
        }
        // Bytes after the last level are left alone: `stage_stage_map.qxt` has two, and the
        // engine stops reading where this does.
        Ok(Self {
            format,
            flags,
            levels,
        })
    }

    pub fn width(&self) -> usize {
        self.levels[0].width
    }

    pub fn height(&self) -> usize {
        self.levels[0].height
    }

    /// Level `level` as `RGBA8888`, rows from the first stored, which is the one a UV with
    /// `v = 0` samples — the engine uploads the rows as they are, and flipping them puts the
    /// faces of the characters in the wrong places.
    pub fn rgba(&self, level: usize) -> Option<Vec<u8>> {
        let Level {
            width,
            height,
            data,
        } = self.levels.get(level)?;
        let (width, height) = (*width, *height);
        Some(match self.format {
            Format::Rgb8 => data
                .chunks_exact(3)
                .flat_map(|texel| [texel[0], texel[1], texel[2], 0xff])
                .collect(),
            Format::Rgba8 => data.clone(),
            Format::AtcRgb => crate::video::atc::decode(data, width, height, false)
                .into_iter()
                .flatten()
                .collect(),
            Format::AtcExplicitAlpha => crate::video::atc::decode(data, width, height, true)
                .into_iter()
                .flatten()
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.qxt` with the header the exporter writes.
    pub(crate) fn file(width: u32, height: u32, format: u32, flags: u32, texels: &[u8]) -> Vec<u8> {
        let mut data = b"QX\0\0QXT\0".to_vec();
        for word in [0x0124_0028, width, height, format, 0, 0, flags, 0] {
            data.extend_from_slice(&word.to_le_bytes());
        }
        data.extend_from_slice(texels);
        data
    }

    #[test]
    fn an_rgb_texture_reads_its_whole_mip_chain() {
        // 4×2, then 2×1 and 1×1: 24 + 6 + 3 bytes.
        let texels: Vec<u8> = (0..33).collect();
        let texture = Texture::parse(&file(4, 2, 1, Texture::MIPMAPS, &texels)).unwrap();
        let sizes: Vec<_> = texture.levels.iter().map(|l| (l.width, l.height, l.data.len())).collect();
        assert_eq!(sizes, [(4, 2, 24), (2, 1, 6), (1, 1, 3)]);
        assert_eq!(texture.rgba(2).unwrap(), [30, 31, 32, 0xff]);
        // One byte short of the last level.
        assert_eq!(
            Texture::parse(&file(4, 2, 1, Texture::MIPMAPS, &texels[..32])).unwrap_err(),
            Error::Truncated { at: 40 + 33 }
        );
    }

    #[test]
    fn a_compressed_level_below_four_texels_takes_a_whole_block() {
        // 8×8 ATC RGB: 4 blocks, then 4×4, 2×2 and 1×1 at one block each.
        let texture = Texture::parse(&file(8, 8, 0xc, Texture::MIPMAPS, &[0; 8 * 7])).unwrap();
        assert_eq!(texture.levels.len(), 4);
        assert!(texture.levels[1..].iter().all(|level| level.data.len() == 8));
        assert_eq!(texture.rgba(3).unwrap().len(), 4);
    }

    #[test]
    fn what_is_not_a_known_texture_is_refused() {
        assert_eq!(Texture::parse(b"QX\0\0QXM\0").unwrap_err(), Error::Signature);
        let mut old = file(1, 1, 1, 0, &[0; 3]);
        old[8] = 39;
        assert_eq!(Texture::parse(&old).unwrap_err(), Error::Version(39));
        assert!(matches!(Texture::parse(&file(1, 1, 4, 0, &[0; 2])), Err(Error::Unsupported(_))));
        assert!(matches!(Texture::parse(&file(0, 1, 1, 0, &[])), Err(Error::Invalid(_))));
    }
}
