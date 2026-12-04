# Foundations

## The unit: `u`

Everything is drawn on a **1920×1080 canvas** and multiplied by

```
u = max(0.5, height / 1080)
```

where `height` is the theme's (or the overlay's) own height — the window minus the TV overscan
margin. A 54 px title is `54 * u`: 36 px on a 720p TV, 108 px on 4K. Strokes of 1 px stay 1 px.
Write sizes as `n * theme.u` (or `modal.u`, `panel.u`, `settingsView.u`), never as bare pixels: the
older overlays that did (the Quick Menu, the folder picker) are the ones that look small on a TV.

## Color

### Roles

The theme never names a color: it reads **roles** from `HtpcController`, resolved by
`resolve_colors()` in `src/ui/htpc_themes.rs` from the palette and accent the player chose. The
same roles are available to community themes.

| Role (QML) | Use | Derivation |
|---|---|---|
| `bgColor` | Screen background (bottom of the gradient) | palette `dark` / `background` |
| `bgAltColor` | Screen background (top of the gradient) | palette `window` / `background_alt` |
| `surfaceSolidColor` | Panels, modals, toasts | palette `button` / `surface` |
| `surfaceColor` | Resting rows, cards over art | surfaceSolid at `0xd8` dark, `0xe6`–`0xec` light |
| `borderColor` | Hairlines, resting outlines | palette `mid`/`border` at `0x66`–`0xaa` |
| `textColor` | Primary text | palette text |
| `mutedColor` | Descriptions, values at rest, captions | palette placeholder / muted |
| `accentColor` | Focus, the chosen item, primary actions | palette highlight, or the player's accent |
| `accentTextColor` | Text and glyphs on accent | `#141619` if accent luminance > 158, else `#ffffff` |
| `accentSoftColor` | Focused row fill | accent at `0x38` dark / `0x26` light |
| `accentGlowColor` | Halo behind the chosen cover | accent at `0x88`–`0x8c` |
| `reelBgColor` | Capsules over art (reserved) | bg darkened 40% at `0xe4` |
| `warningColor`, `errorColor` | Toast borders, warnings | palette |

**The accent is a signal, not a decoration.** It marks exactly one thing per area: the chosen
cover, the focused row, the active tab, the primary button, the progress, the wheel's major
notches. A second accented element in the same area means one of them is wrong.

### Palettes

X-Wheel opens with **`laranja`** (a Zeebx color theme, dark) and declares one of its own,
**Zeebo Classic** (light). Any Zeebx color theme works, and the player can override the accent
with one of eight presets — see [`tokens.json`](tokens.json) (`color.palette`, `color.accentPreset`).
Light palettes must keep working: never rely on white text over `bgColor`.

### Neutral overlays

Some shading is fixed, because it acts on the art, which has its own colors: the top and bottom
vignettes, drop shadows, the gloss and spine of a case, the translucent white "glass" of chips and
ghost buttons, the dim behind overlays. Their values are under `color.neutral` in the tokens.
Glass steps: `0.06` (ghost), `0.08` (chip), `0.12` (focused chip, track), `0.14` (switch off,
borders).

## Typography

**Titillium Web** (SIL OFL 1.1), embedded and set as the application font, so every `Text`
without a family uses it — themes included. Five weights: Light 300, Regular 400, SemiBold 600,
Bold 700, Black 900.

| Style | Size | Weight | Where |
|---|---|---|---|
| Wordmark | 26, tracking 5 | Black | ZEEBX |
| Display title | 54, line height 0.95 | Bold | Details modal, 2 lines max |
| Game headline | 50 | Bold | The chosen game on the library |
| Counter | 44 | Light | `04 / 63`, zero-padded |
| Screen headline | 40 | Bold | Settings |
| Clock, empty state | 34 | Light, SemiBold | |
| Tab, panel title | 24 | SemiBold active / Regular | |
| Row label, large body | 23 | Regular, SemiBold focused | Settings rows, details description (line height 1.18) |
| Body | 21 | Regular | Library description, 3 lines max (line height 1.15) |
| Value, chip | 19–20 | SemiBold | |
| Pad name | 16 | SemiBold | Controller pill |
| Caption | 15 | Regular | File path, info lines |
| Small caps | 13, tracking 1.5 | Regular, uppercase | Date |
| Overline | 12–14, tracking 2–4 | Bold, uppercase | HTPC, panel section titles |

Numbers that change (clock, counter) are **Light**; names are **Bold**; labels at rest are
**Regular** and become **SemiBold** with focus. A prompt's label is `0.6 ×` its glyph's size.

## Layout

The library is a fixed vertical stack on the 1080p canvas, with a **56 px gutter** on each side:

| Band | y | Height | Content |
|---|---|---|---|
| Top bar | 36 | 56 | Wordmark · tabs · controller pill · clock |
| Icon reel | 128 | 84 | 13 tiles on an arc |
| Stage | 226 | 520 | 5 cover slots, floor line at 90% |
| Info | 788 | 170 | Title, rating + description · counter + progress |
| Footer | bottom − 36 | 40 | Prompts · Quick Menu combo |

Settings and the details modal use a **64 px gutter**. Overlays center their card, and the
controller panel hangs from the top right, under the pill that opened it.

**Overscan.** The whole theme lives inside `safeFrame`, inset by the player's overscan setting
(0–8% of the shorter side): never position anything against the window instead.

### Spacing

Steps (×u): 4 · 6 · 10 · 14 · 18 · 22 · 28 · 40, plus the gutters 56 and 64. Related things sit
10–14 apart, groups 22–28, sections 40+.

### Radii

| Radius | Use |
|---|---|
| 8 | Reel tiles, covers on the stage |
| 12 | Value chips, panel rows, the cover's focus ring |
| 14 | The case in the details |
| 16 | Settings rows and their highlight |
| 22 | Controller panel |
| 30 | Details modal |
| height / 2 | Buttons, chips, the tabs pill, switches, pills, progress bars |

## Elevation

X-Wheel has three levels and shows them with light, not with many shadows:

1. **Ground** — the backdrop: gradient `bgAlt → bg`, the user's Z-Wheel stage art at 28% if there
   is one, the accent glow, the wheel, the vignettes.
2. **Stage** — covers and tiles: a drop shadow (`#5a000000`, offset 14·zoom), the chosen cover's
   halo (`accentGlow`, 10 px out, 55%).
3. **Overlay** — panels and modals: opaque `surfaceSolid`, a hairline border, and the ground dimmed
   behind (35% for a panel, 78% for a modal).

## Iconography

- **Controller buttons** — always `ButtonGlyph` / `PromptHint`, never text like "A" or "Start":
  the icon follows the pad in use (Xbox, PlayStation, Switch, Steam Deck, generic, or the Z-Pad).
  See the [glyph sheet](https://github.com/rebquaker/gamepad-glyphs/blob/main/sheet.png).
- **Line icons** — Lucide, from the font the desktop frontend embeds (`qrc:/zeebx/lucide.ttf`):
  settings categories use `layout-grid`, `folder-open`, `monitor`, `volume-2`, `gamepad-2`,
  `settings`. Adding one means adding it to `tools/icons.py`.
- **Game marks** — the game's own `.mif` icon on the reel (every game has one), its cover on the
  stage. Never a publisher's logo in the place of the game's.
- **The star** — `★` (U+2605) is the favorite, always on an accent disc when on a case.
