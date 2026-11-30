# gamepad-glyphs

[![crates.io](https://img.shields.io/crates/v/gamepad-glyphs.svg)](https://crates.io/crates/gamepad-glyphs)
[![docs.rs](https://docs.rs/gamepad-glyphs/badge.svg)](https://docs.rs/gamepad-glyphs)
[![CI](https://github.com/rebquaker/gamepad-glyphs/actions/workflows/ci.yml/badge.svg)](https://github.com/rebquaker/gamepad-glyphs/actions/workflows/ci.yml)

Button prompt icons that follow the connected controller.

"Press **A**" is wrong on a PlayStation pad, where that button is **✕**, and on a Nintendo pad,
where **A** is the button on the *right*. `gamepad-glyphs` answers the two questions behind a
correct prompt:

1. **Which controller is this?** `Family::detect` reads the USB vendor/product IDs, falling back
   to the name the system reports: Xbox 360, Xbox One/Series, PlayStation 3/4/5, Nintendo Switch,
   Steam Deck, or generic.
2. **What does that button look like on it?** `glyph` draws any button of any family as a small,
   self-contained SVG; `label` gives the short text (`"A"`, `"✕"`, `"LB"`, `"ZR"`, `"Options"`).

![every glyph of every family](https://raw.githubusercontent.com/rebquaker/gamepad-glyphs/main/sheet.png)

```rust
use gamepad_glyphs::{Button, Family, Style, glyph, label};

let family = Family::detect(Some(0x054c), Some(0x0ce6), "DualSense Wireless Controller");
assert_eq!(family, Family::PlayStation5);
assert_eq!(label(family, Button::South), "✕");

let icon = glyph(family, Button::South, &Style::default());
std::fs::write("cross.svg", &icon.svg).unwrap();
```

## Buttons are positions

Buttons are named by **position**, as SDL and `gilrs` do: `Button::South` is the bottom face
button on every pad — A on Xbox, ✕ on PlayStation, B on Nintendo. Bind your actions to positions
once and the prompts follow whatever is plugged in.

## The SVG

- Paths only: no `<text>`, no fonts, no external references. It renders the same in a browser, in
  Qt, or in `resvg` built without its `text` feature.
- Every glyph is 64 units tall; round buttons are 64 wide, bumpers, triggers and center buttons
  wider (`Glyph::width`).
- `Style` sets the body and symbol colors, and whether face buttons use their family's colors
  (Xbox's green A, PlayStation's blue ✕…).
- `badge(shape, text, style)` draws your own buttons — an arcade stick's numbers, a keyboard key —
  in the same style.

The button *conventions* (letters, shapes and colors printed on the pads) are reproduced; the
manufacturers' logos are not — the guide button is a generic home symbol on every family.

## Features

| Feature  | Adds |
|----------|------|
| `raster` | `raster::render(&glyph, height)`: straight RGBA pixels, through `resvg` (pure Rust) |
| `gilrs`  | `Family::from_gilrs(&gamepad)`, `Button::from_gilrs` / `Button::to_gilrs` |

With no feature the crate has no dependencies.

## Steam Input

Steam Input hides the real pad behind a virtual Xbox 360 one (`28de:11ff`), and that is all the
system reports. `Family::is_steam_virtual` tells you when that happens — on a Steam Deck, where
Steam sets `SteamDeck=1`, the right answer is `Family::SteamDeck`.

## Examples

```text
cargo run -p gamepad-glyphs --example sheet  --features raster -- sheet.png   # every glyph
cargo run -p gamepad-glyphs --example detect --features gilrs                 # your pads
```

## Origin

Built for [Zeebx](https://github.com/ZeebxTeam/zeebx-emu), the Zeebo emulator, where it draws the prompts
of the TV interface. It is developed there, in `crates/gamepad-glyphs`, and mirrored here.

## License

GPL-2.0-or-later: the GNU General Public License, version 2 or (at your option) any later
version — see [`LICENSE`](LICENSE). A program that uses this crate must be distributed under a
compatible license (GPLv2 or later, or GPLv3).

Version 0.1.0 was published under MIT OR Apache-2.0 by mistake and is yanked; from 0.2.0 on the
crate is GPL-2.0-or-later, as the project it comes from.
