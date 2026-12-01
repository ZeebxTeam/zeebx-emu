//! A tiny stroke font: the letters and digits printed on buttons, as SVG path data.
//!
//! Each character lives in a 10 × 14 box (y grows down) and is drawn with a round-capped stroke.
//! Paths, not `<text>`: a glyph has to look the same in every renderer, including `resvg` built
//! without its `text` feature, and without depending on which fonts are installed.

/// Width of a character cell.
pub(crate) const CELL_W: f32 = 10.0;
/// Height of a character cell.
pub(crate) const CELL_H: f32 = 14.0;
/// Space between two characters.
pub(crate) const GAP: f32 = 3.0;

/// The path for `c`, or `None` for a character the font does not have.
pub(crate) fn path(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_uppercase() {
        'A' => "M1 14L5 0L9 14M2.4 9.2L7.6 9.2",
        'B' => "M1.5 0L1.5 14M1.5 0L5.4 0C9 0 9 6.6 5.4 6.6L1.5 6.6M5.4 6.6C9.8 6.6 9.8 14 5.4 14L1.5 14",
        'C' => "M9 2.4C7.6 -0.6 1 -0.8 1 7C1 14.8 7.6 14.6 9 11.6",
        'D' => "M1.5 0L1.5 14L4.6 14C10 14 10 0 4.6 0Z",
        'E' => "M9 0L1.5 0L1.5 14L9 14M1.5 7L7.4 7",
        'F' => "M9 0L1.5 0L1.5 14M1.5 7L7.4 7",
        'G' => "M9 2.4C7.6 -0.6 1 -0.8 1 7C1 14.8 9 14.8 9 9L9 7.6L5.4 7.6",
        'H' => "M1.5 0L1.5 14M8.5 0L8.5 14M1.5 7L8.5 7",
        'I' => "M2.5 0L7.5 0M5 0L5 14M2.5 14L7.5 14",
        'J' => "M8 0L8 10C8 14.6 1.6 14.6 1.4 10.4",
        'K' => "M1.5 0L1.5 14M9 0L1.5 8.4M4.2 5.6L9 14",
        'L' => "M1.5 0L1.5 14L9 14",
        'M' => "M1 14L1 0L5 9L9 0L9 14",
        'N' => "M1.5 14L1.5 0L8.5 14L8.5 0",
        'O' => "M5 0C-0.4 0 -0.4 14 5 14C10.4 14 10.4 0 5 0Z",
        'P' => "M1.5 14L1.5 0L5.6 0C9.8 0 9.8 7.4 5.6 7.4L1.5 7.4",
        'Q' => "M5 0C-0.4 0 -0.4 14 5 14C10.4 14 10.4 0 5 0ZM6 10L9.4 14.2",
        'R' => "M1.5 14L1.5 0L5.6 0C9.8 0 9.8 7.4 5.6 7.4L1.5 7.4M5.4 7.4L9 14",
        'S' => "M8.8 2.4C7.8 -0.4 1.4 -0.6 1.4 3.6C1.4 7.4 8.8 6.4 8.8 10.4C8.8 14.6 2.2 14.6 1.2 11.6",
        'T' => "M0.8 0L9.2 0M5 0L5 14",
        'U' => "M1.5 0L1.5 9.6C1.5 14.8 8.5 14.8 8.5 9.6L8.5 0",
        'V' => "M1 0L5 14L9 0",
        'W' => "M0.4 0L2.6 14L5 4L7.4 14L9.6 0",
        'X' => "M1.2 0L8.8 14M8.8 0L1.2 14",
        'Y' => "M1 0L5 7L9 0M5 7L5 14",
        'Z' => "M1.2 0L8.8 0L1.2 14L8.8 14",
        '0' => "M5 0C0.4 0 0.4 14 5 14C9.6 14 9.6 0 5 0Z",
        '1' => "M2.4 2.8L5.6 0L5.6 14M2.4 14L8.6 14",
        '2' => "M1.4 3.2C2 -0.8 8.6 -0.6 8.6 3.8C8.6 7.6 1.2 9.6 1.2 14L8.8 14",
        '3' => "M1.4 1.4C3.4 -0.8 8.6 -0.2 8.4 3.4C8.2 6.4 5 6.8 3.8 6.8C6.8 6.8 9 8 9 10.4C9 14.4 3 14.8 1.2 12.4",
        '4' => "M6.8 14L6.8 0L1 9.6L9.2 9.6",
        '5' => "M8.4 0L2 0L1.4 6.4C4.4 4.8 9 5.6 9 9.8C9 14.4 3 14.8 1.2 12.4",
        '6' => "M8.2 1.4C6 -1 1 0 1 8C1 15.2 9 15 9 9.8C9 5.2 2.4 4.6 1.2 8.6",
        '7' => "M1.2 0L8.8 0L3.6 14",
        '8' => "M5 6.8C1.6 6.8 1.6 0 5 0C8.4 0 8.4 6.8 5 6.8C0.8 6.8 0.8 14 5 14C9.2 14 9.2 6.8 5 6.8Z",
        '9' => "M8.8 5.4C7.6 9.4 1 8.8 1 4.2C1 -1 9 -1.2 9 6C9 14 4 15 1.8 12.6",
        '+' => "M5 2.5L5 11.5M0.5 7L9.5 7",
        '-' | '−' => "M1.5 7L8.5 7",
        _ => return None,
    })
}

/// Width of `text` in font units, counting only the characters the font has.
pub(crate) fn width(text: &str) -> f32 {
    let n = text.chars().filter(|&c| path(c).is_some()).count() as f32;
    if n == 0.0 {
        0.0
    } else {
        n * CELL_W + (n - 1.0) * GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_letters_digits_and_signs() {
        for c in ('A'..='Z').chain('0'..='9').chain(['+', '-', '−']) {
            assert!(path(c).is_some(), "{c}");
        }
        assert!(path('a').is_some(), "lowercase is drawn as uppercase");
        assert!(path('?').is_none());
        assert_eq!(width("LB"), 23.0);
        assert_eq!(width(""), 0.0);
    }
}
