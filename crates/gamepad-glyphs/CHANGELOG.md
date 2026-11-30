# Changelog

## 0.2.0

- **License: GPL-2.0-or-later** (was MIT OR Apache-2.0). 0.1.0 carried the wrong license and is
  yanked. No API changes: moving from 0.1.0 needs nothing but the license being acceptable.

## 0.1.0

First release.

- `Family::detect`: Xbox 360, Xbox One/Series, PlayStation 3/4/5, Nintendo Switch, Steam Deck and
  generic pads, from USB vendor/product IDs and the system's name; Steam Input's virtual pad
  recognized (`Family::is_steam_virtual`).
- `glyph`: every `Button` of every `Family` as a self-contained, paths-only SVG, with the
  families' face-button colors (`Style::colored`).
- `label`: the short text of a button (`"A"`, `"✕"`, `"LB"`, `"ZR"`, `"Options"`).
- `badge`: your own buttons in the same style, with a built-in stroke font (A–Z, 0–9, `+`, `-`).
- Feature `raster`: `raster::render` to straight RGBA through `resvg`.
- Feature `gilrs`: `Family::from_gilrs`, `Button::from_gilrs` / `Button::to_gilrs`.
