//! Turning a [`Glyph`] into pixels, with `resvg` (feature `raster`).

use resvg::{tiny_skia, usvg};

use crate::Glyph;

/// Pixels of a rendered glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height` pixels, row by row, as **straight** (not premultiplied) RGBA, 8 bits per
    /// channel — what `image::RgbaImage`, Qt's `Format_RGBA8888` and most texture uploads expect.
    pub rgba: Vec<u8>,
}

/// Renders `glyph` `height` pixels tall, keeping its aspect ratio. `None` when `height` is zero
/// or absurdly large (over 4096).
pub fn render(glyph: &Glyph, height: u32) -> Option<Image> {
    if height == 0 || height > 4096 {
        return None;
    }
    let tree = usvg::Tree::from_str(&glyph.svg, &usvg::Options::default()).ok()?;
    let scale = height as f32 / glyph.height;
    let width = (glyph.width * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for pixel in pixmap.pixels() {
        let c = pixel.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some(Image { width, height, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Button, Family, Style, glyph};

    #[test]
    fn renders_at_the_asked_height_and_aspect() {
        let icon = glyph(Family::XboxOne, Button::LeftShoulder, &Style::default());
        let image = render(&icon, 32).unwrap();
        assert_eq!(image.height, 32);
        assert_eq!(image.width, (icon.width / 2.0).round() as u32);
        assert_eq!(image.rgba.len(), (image.width * image.height * 4) as usize);
        // The center is painted, the corner of a pill is not.
        let at = |x: u32, y: u32| image.rgba[((y * image.width + x) * 4 + 3) as usize];
        assert!(at(image.width / 2, 16) > 200);
        assert_eq!(at(0, 0), 0);
        assert!(render(&icon, 0).is_none());
    }
}
