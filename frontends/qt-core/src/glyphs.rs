//! Controller button icons for QML: `image://zeebx/glyph/<family>/<button>/<px>[/<bg>/<fg>]`.
//!
//! `family` is a `gamepad-glyphs` family id (`xbox_one`, `ps5`, `switch`…) or `zpad`, the
//! Zeebo's own pad, which that crate does not know; `button` is a `gamepad_glyphs::Button` id;
//! `px` the height to draw at; `bg` and `fg`, optional `rrggbb` colors for the button's body and
//! its symbols. The address carries the size because the provider is handed none: drawn from
//! vectors, an icon asked at the size it is shown stays sharp on a 4K TV.

use gamepad_glyphs::{Button, Family, Shape, Style, badge, glyph, raster};
use zeebx::video::icon::Image;

/// The Z-Pad's face buttons are numbered: 1 at the bottom, 4 on the right, 2 on the left and
/// 3 on top, as the HTPC prompts have always called them.
fn zpad(button: Button, style: &Style) -> gamepad_glyphs::Glyph {
    let (shape, text) = match button {
        Button::South => (Shape::Circle, "1"),
        Button::East => (Shape::Circle, "4"),
        Button::West => (Shape::Circle, "2"),
        Button::North => (Shape::Circle, "3"),
        Button::LeftShoulder | Button::LeftTrigger => (Shape::Pill, "ZL"),
        Button::RightShoulder | Button::RightTrigger => (Shape::Pill, "ZR"),
        // Everything else looks like any pad's.
        other => return glyph(Family::Generic, other, style),
    };
    badge(shape, text, style)
}

/// The icon for `address` (without the `image://zeebx/` scheme), or `None` when it is malformed.
pub fn image(address: &str) -> Option<Image> {
    let mut parts = address.split('/').skip(1);
    let family = parts.next()?;
    let button = Button::from_id(parts.next()?)?;
    let px: u32 = parts.next()?.parse().ok()?;
    let mut style = Style::default();
    if let (Some(bg), Some(fg)) = (parts.next(), parts.next()) {
        style.background = gamepad_glyphs::Color::from_hex(bg)?;
        style.foreground = gamepad_glyphs::Color::from_hex(fg)?;
    }
    let icon = match family {
        "zpad" => zpad(button, &style),
        id => glyph(Family::from_id(id)?, button, &style),
    };
    let image = raster::render(&icon, px.clamp(8, 512))?;
    Some(Image {
        width: image.width as usize,
        height: image.height as usize,
        rgba: image.rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_parsed() {
        let icon = image("glyph/ps5/south/48").unwrap();
        assert_eq!(icon.height, 48);
        assert_eq!(icon.rgba.len(), icon.width * icon.height * 4);
        assert!(image("glyph/zpad/east/32/101010/ffffff").is_some());
        assert!(image("glyph/xbox_one/left_shoulder/32").unwrap().width > 32);
        assert!(image("glyph/nope/south/32").is_none());
        assert!(image("glyph/ps5/nope/32").is_none());
        assert!(image("glyph/ps5/south/big").is_none());
        assert!(image("glyph/ps5/south/32/zzzzzz/ffffff").is_none());
    }
}
