//! Drawing the buttons as SVG.
//!
//! Every glyph is 64 units tall. Round buttons are 64 wide; shoulders, triggers and the center
//! buttons are wider, because that is their shape on the pad — [`Glyph::width`] says how wide.

use std::fmt::Write as _;

use crate::{Button, Family, font};

/// The height of every glyph, in SVG units.
const H: f32 = 64.0;

/// An sRGB color with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha: 255 is opaque.
    pub a: u8,
}

impl Color {
    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// A color with alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    /// Parses `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional).
    pub fn from_hex(hex: &str) -> Option<Color> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok();
        let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        match hex.len() {
            3 => Some(Color::rgb(digit(0)? * 17, digit(1)? * 17, digit(2)? * 17)),
            6 => Some(Color::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Color::rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }

    /// The same color with its alpha multiplied by `factor`.
    fn faded(self, factor: f32) -> Color {
        Color { a: (self.a as f32 * factor).round().clamp(0.0, 255.0) as u8, ..self }
    }

    /// `fill="#rrggbb" fill-opacity="…"` (or `stroke…` for `attr = "stroke"`).
    fn paint(self, attr: &str) -> String {
        let mut out = format!(r##"{attr}="#{:02x}{:02x}{:02x}""##, self.r, self.g, self.b);
        if self.a != 255 {
            let _ = write!(out, r#" {attr}-opacity="{:.3}""#, self.a as f32 / 255.0);
        }
        out
    }
}

/// How the glyphs are painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Style {
    /// The button's body.
    pub background: Color,
    /// Letters, symbols and the rim.
    pub foreground: Color,
    /// Paint the face buttons in their family's colors (Xbox's green A, PlayStation's blue ✕…)
    /// instead of `foreground`. Families without colored buttons ignore it.
    pub colored: bool,
}

impl Default for Style {
    /// Light symbols on a dark button, with the families' colors.
    fn default() -> Self {
        Style {
            background: Color::rgb(0x1e, 0x21, 0x28),
            foreground: Color::rgb(0xf2, 0xf4, 0xf7),
            colored: true,
        }
    }
}

/// A drawn button.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// A complete, standalone SVG document.
    pub svg: String,
    /// Its width, in the same units as `height`.
    pub width: f32,
    /// Its height: always 64.
    pub height: f32,
}

/// The outline of a [`badge`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A round face button.
    Circle,
    /// A rounded square.
    Square,
    /// A wide capsule, like a bumper or a center button.
    Pill,
    /// A trigger: round on top, flat below.
    Trigger,
}

/// Draws `button` as `family` prints it.
pub fn glyph(family: Family, button: Button, style: &Style) -> Glyph {
    use Button::*;
    match button {
        South | East | West | North => face(family, button, style),
        DPadUp | DPadDown | DPadLeft | DPadRight | DPad => dpad(button, style),
        LeftShoulder | RightShoulder => badge(Shape::Pill, crate::label(family, button), style),
        LeftTrigger | RightTrigger => badge(Shape::Trigger, crate::label(family, button), style),
        LeftStick | RightStick | LeftStickClick | RightStickClick => stick(family, button, style),
        Start | Select => center(family, button, style),
        Guide => {
            let mut c = Canvas::new(H);
            c.base(Shape::Circle, style);
            c.stroke(
                "M20 34L32 22.5L44 34M24.5 30.5L24.5 43L39.5 43L39.5 30.5",
                style.foreground,
                3.4,
            );
            c.finish()
        }
    }
}

/// A button outline with `text` on it, in the same style as the glyphs: for buttons of your own
/// (an arcade stick's numbered buttons, a keyboard key…). Only letters, digits, `+` and `-` are
/// drawn; anything else is skipped.
pub fn badge(shape: Shape, text: &str, style: &Style) -> Glyph {
    let chars = text.chars().filter(|&c| font::path(c).is_some()).count();
    let (width, size) = match shape {
        Shape::Circle | Shape::Square => (H, if chars <= 1 { 24.0 } else { 17.0 }),
        Shape::Pill => ((48.0 + chars as f32 * 16.0).max(80.0), 19.0),
        Shape::Trigger => ((44.0 + chars as f32 * 16.0).max(72.0), 19.0),
    };
    let mut c = Canvas::new(width);
    c.base(shape, style);
    let y = if shape == Shape::Trigger { 34.0 } else { 32.0 };
    c.text(text, width / 2.0, y, size, style.foreground);
    c.finish()
}

fn face(family: Family, button: Button, style: &Style) -> Glyph {
    let mut c = Canvas::new(H);
    c.base(Shape::Circle, style);
    let tint = |hex: &str| {
        if style.colored {
            Color::from_hex(hex).unwrap_or(style.foreground)
        } else {
            style.foreground
        }
    };
    match family {
        Family::PlayStation3 | Family::PlayStation4 | Family::PlayStation5 => {
            let (path, color) = match button {
                Button::South => ("M23.5 23.5L40.5 40.5M40.5 23.5L23.5 40.5", tint("#82aee8")),
                Button::East => ("M32 21.5A10.5 10.5 0 1 0 32 42.5A10.5 10.5 0 1 0 32 21.5Z", tint("#ec6870")),
                Button::West => ("M23 23L41 23L41 41L23 41Z", tint("#d78ed4")),
                _ => ("M32 19.5L43.5 39.5L20.5 39.5Z", tint("#3ccaa3")),
            };
            c.stroke(path, color, 4.2);
        }
        Family::Generic => {
            let lit = match button {
                Button::North => 0,
                Button::East => 1,
                Button::South => 2,
                _ => 3,
            };
            for (i, (x, y)) in [(32.0, 17.0), (47.0, 32.0), (32.0, 47.0), (17.0, 32.0)].into_iter().enumerate() {
                if i == lit {
                    let _ = write!(c.body, r#"<circle cx="{x}" cy="{y}" r="6.5" {}/>"#, style.foreground.paint("fill"));
                } else {
                    let _ = write!(
                        c.body,
                        r#"<circle cx="{x}" cy="{y}" r="5" fill="none" {} stroke-width="2"/>"#,
                        style.foreground.faded(0.4).paint("stroke")
                    );
                }
            }
        }
        _ => {
            let color = match (family, button) {
                (Family::Xbox360 | Family::XboxOne, Button::South) => tint("#6dbf4a"),
                (Family::Xbox360 | Family::XboxOne, Button::East) => tint("#e65045"),
                (Family::Xbox360 | Family::XboxOne, Button::West) => tint("#3d8fe8"),
                (Family::Xbox360 | Family::XboxOne, Button::North) => tint("#f2c230"),
                _ => style.foreground,
            };
            c.text(crate::label(family, button), 32.0, 32.0, 24.0, color);
        }
    }
    c.finish()
}

fn dpad(button: Button, style: &Style) -> Glyph {
    let mut c = Canvas::new(H);
    let bg = style.background;
    let _ = write!(
        c.body,
        r#"<path d="M23 5H41V23H59V41H41V59H23V41H5V23H23Z" {} {} stroke-width="4" stroke-linejoin="round"/>"#,
        bg.paint("fill"),
        bg.paint("stroke")
    );
    let _ = write!(
        c.body,
        r#"<path d="M23 5H41V23H59V41H41V59H23V41H5V23H23Z" fill="none" {} stroke-width="1.6" stroke-linejoin="round"/>"#,
        style.foreground.faded(0.22).paint("stroke")
    );
    let arms = [
        (Button::DPadUp, "M25 8H39V24H25Z", "M32 11L36.5 17.5H27.5Z"),
        (Button::DPadDown, "M25 40H39V56H25Z", "M32 53L36.5 46.5H27.5Z"),
        (Button::DPadLeft, "M8 25H24V39H8Z", "M11 32L17.5 27.5V36.5Z"),
        (Button::DPadRight, "M40 25H56V39H40Z", "M53 32L46.5 27.5V36.5Z"),
    ];
    for (arm, rect, arrow) in arms {
        let lit = button == arm;
        let fill = match (button, lit) {
            (Button::DPad, _) => style.foreground.faded(0.5),
            (_, true) => style.foreground,
            _ => style.foreground.faded(0.16),
        };
        let _ = write!(c.body, r#"<path d="{rect}" {}/>"#, fill.paint("fill"));
        if lit || button == Button::DPad {
            let _ = write!(c.body, r#"<path d="{arrow}" {}/>"#, bg.paint("fill"));
        }
    }
    c.finish()
}

fn stick(family: Family, button: Button, style: &Style) -> Glyph {
    let mut c = Canvas::new(H);
    c.base(Shape::Circle, style);
    let clicked = matches!(button, Button::LeftStickClick | Button::RightStickClick);
    let cap = if clicked { style.foreground.faded(0.18) } else { Color::rgba(0, 0, 0, 0) };
    let _ = write!(
        c.body,
        r#"<circle cx="32" cy="32" r="18" {} {} stroke-width="2.4"/>"#,
        cap.paint("fill"),
        style.foreground.faded(0.5).paint("stroke")
    );
    if clicked {
        c.text(crate::label(family, button), 32.0, 32.0, 14.0, style.foreground);
    } else {
        let side = if button == Button::LeftStick { "L" } else { "R" };
        c.text(side, 32.0, 32.0, 15.0, style.foreground);
        // Four small arrows around the cap: "move the stick".
        let arrows = "M32 4.5L35 8.5H29ZM32 59.5L35 55.5H29ZM4.5 32L8.5 29V35ZM59.5 32L55.5 29V35Z";
        let _ = write!(c.body, r#"<path d="{arrows}" {}/>"#, style.foreground.faded(0.8).paint("fill"));
    }
    c.finish()
}

fn center(family: Family, button: Button, style: &Style) -> Glyph {
    let start = button == Button::Start;
    if family == Family::Switch {
        let mut c = Canvas::new(H);
        c.base(Shape::Circle, style);
        let path = if start { "M32 22V42M22 32H42" } else { "M22 32H42" };
        c.stroke(path, style.foreground, 4.0);
        return c.finish();
    }
    let mut c = Canvas::new(80.0);
    c.base(Shape::Pill, style);
    let fg = style.foreground;
    const MENU: &str = "M28 24H52M28 32H52M28 40H52";
    const PLAY: &str = "M34 22L50 32L34 42Z";
    const BAR: &str = "M28 28H52V36H28Z";
    match (family, start) {
        (Family::Xbox360, true) | (Family::PlayStation3 | Family::Generic, true) => c.fill(PLAY, fg),
        (Family::Xbox360, false) => c.fill("M46 22L30 32L46 42Z", fg),
        (Family::PlayStation3 | Family::Generic, false) => c.fill(BAR, fg),
        (Family::PlayStation4 | Family::PlayStation5, false) => {
            c.stroke("M32 22L35 31M40 20L40 30M48 22L45 31M30 42H50", fg, 3.4)
        }
        (_, true) => c.stroke(MENU, fg, 3.6),
        (_, false) => {
            // View: two overlapping windows, the front one hiding the back one's corner.
            let _ = write!(
                c.body,
                r#"<rect x="27" y="20" width="17" height="14" rx="3" fill="none" {} stroke-width="3"/><rect x="36" y="29" width="17" height="14" rx="3" {} {} stroke-width="3"/>"#,
                fg.paint("stroke"),
                style.background.paint("fill"),
                fg.paint("stroke")
            );
        }
    }
    c.finish()
}

/// An SVG being written.
struct Canvas {
    width: f32,
    body: String,
}

impl Canvas {
    fn new(width: f32) -> Canvas {
        Canvas { width, body: String::new() }
    }

    /// The button's body: its outline filled, a faint rim and a soft highlight on top.
    fn base(&mut self, shape: Shape, style: &Style) {
        let w = self.width;
        let outline = match shape {
            Shape::Circle => "M32 3A29 29 0 1 0 32 61A29 29 0 1 0 32 3Z".to_string(),
            Shape::Square => "M16 5H48Q59 5 59 16V48Q59 59 48 59H16Q5 59 5 48V16Q5 5 16 5Z".to_string(),
            Shape::Pill => format!("M24 10H{x}A22 22 0 0 1 {x} 54H24A22 22 0 0 1 24 10Z", x = w - 24.0),
            Shape::Trigger => {
                let (l, r) = (4.0, w - 4.0);
                format!(
                    "M{a} 57Q{l} 57 {l} 51L{l} 28C{l} 14 {b} 6 {c} 6L{d} 6C{e} 6 {r} 14 {r} 28L{r} 51Q{r} 57 {f} 57Z",
                    a = l + 6.0,
                    b = l + 10.0,
                    c = l + 22.0,
                    d = r - 22.0,
                    e = r - 10.0,
                    f = r - 6.0,
                )
            }
        };
        let _ = write!(
            self.body,
            r##"<defs><linearGradient id="gg-sheen" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.16"/><stop offset="0.55" stop-color="#ffffff" stop-opacity="0"/></linearGradient></defs><path d="{outline}" {}/><path d="{outline}" fill="url(#gg-sheen)" {} stroke-width="2"/>"##,
            style.background.paint("fill"),
            style.foreground.faded(0.2).paint("stroke"),
        );
    }

    fn stroke(&mut self, path: &str, color: Color, width: f32) {
        let _ = write!(
            self.body,
            r#"<path d="{path}" fill="none" {} stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            color.paint("stroke")
        );
    }

    fn fill(&mut self, path: &str, color: Color) {
        let _ = write!(self.body, r#"<path d="{path}" {} stroke-linejoin="round"/>"#, color.paint("fill"));
    }

    /// `text` in the stroke font, `height` units tall, centered on (`cx`, `cy`).
    fn text(&mut self, text: &str, cx: f32, cy: f32, height: f32, color: Color) {
        let scale = height / font::CELL_H;
        let x0 = cx - font::width(text) * scale / 2.0;
        let y0 = cy - height / 2.0;
        // The stroke is set in font units, so it scales with the letters: 2.2 units is about a
        // sixth of the letter's height, which stays legible down to 16 px.
        let _ = write!(
            self.body,
            r#"<g transform="translate({x0:.2} {y0:.2}) scale({scale:.4})" fill="none" {} stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round">"#,
            color.paint("stroke")
        );
        let mut x = 0.0;
        for path in text.chars().filter_map(font::path) {
            let _ = write!(self.body, r#"<path transform="translate({x})" d="{path}"/>"#);
            x += font::CELL_W + font::GAP;
        }
        self.body.push_str("</g>");
    }

    fn finish(self) -> Glyph {
        let w = self.width;
        Glyph {
            svg: format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{H}" viewBox="0 0 {w} {H}">{}</svg>"#,
                self.body
            ),
            width: w,
            height: H,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors_parse() {
        assert_eq!(Color::from_hex("#fff"), Some(Color::rgb(255, 255, 255)));
        assert_eq!(Color::from_hex("1e2128"), Some(Color::rgb(0x1e, 0x21, 0x28)));
        assert_eq!(Color::from_hex("#00000080"), Some(Color::rgba(0, 0, 0, 0x80)));
        assert_eq!(Color::from_hex("#12"), None);
        assert_eq!(Color::from_hex("#zzzzzz"), None);
    }

    #[test]
    fn uncolored_style_uses_the_foreground_only() {
        let plain = Style { colored: false, ..Style::default() };
        let svg = glyph(Family::XboxOne, Button::South, &plain).svg;
        assert!(!svg.contains("#6dbf4a"));
        let svg = glyph(Family::XboxOne, Button::South, &Style::default()).svg;
        assert!(svg.contains("#6dbf4a"));
    }

    #[test]
    fn wide_buttons_are_wider() {
        let s = Style::default();
        assert_eq!(glyph(Family::XboxOne, Button::South, &s).width, 64.0);
        assert!(glyph(Family::XboxOne, Button::LeftShoulder, &s).width > 64.0);
        assert!(glyph(Family::PlayStation5, Button::Start, &s).width > 64.0);
        assert_eq!(glyph(Family::Switch, Button::Start, &s).width, 64.0);
    }
}
