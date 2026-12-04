# Components

Measures are in 1080p px (×u). "Accent", "surface"… are the color roles of
[`foundations.md`](foundations.md). Each component names the QML that draws it.

---

## Button glyph — `ButtonGlyph.qml`

The icon of one controller button, as the pad in the player's hands prints it.

- **Props:** `button` — a position (`south`, `east`, `west`, `north`, `left_shoulder`,
  `right_shoulder`, `left_trigger`, `right_trigger`, `start`, `select`, `guide`, `dpad`,
  `dpad_up`…, `left_stick`, `left_stick_click`…); `size` (height); `family` (empty = the pad in
  use, or a `gamepad-glyphs` id to show another pad's).
- Drawn as SVG by `gamepad-glyphs`, rasterized at `size × devicePixelRatio`: sharp at any size.
- Width follows the button's shape: round buttons are square, bumpers, triggers and center
  buttons are wider.
- **Never** write a button as text ("A", "Start", "✕") in a prompt.

## Prompt hint — `PromptHint.qml`

A glyph (or several, for a combination) and what it does: `[A] Jogar`.

| Part | Measure |
|---|---|
| Glyph | `size` (36 on the library footer, 34 on settings, 40 in buttons, 28 in panels) |
| Between glyphs | `0.12 × size` |
| Glyph → label | `0.32 × size` |
| Label | `0.6 × size`, `textColor` (or `mutedColor` for secondary), SemiBold when `strong` |

Prompts are clickable (`clicked`). In a row of prompts the primary action comes first and is
`strong`; prompts that do nothing now are hidden, not dimmed.

## Top bar

![](screens/library.jpg)

- **Wordmark:** the Zeebx mark (44), `ZEEBX` (26 Black, tracking 5) over `HTPC` (12 Bold,
  tracking 4, accent).
- **Tabs:** `[LB] Todos  Favoritos [RB]` — labels 24 (active SemiBold `text`, rest Regular
  `muted`), bumper glyphs 30 at 85%, 22 apart. A 4 px accent bar 4 px under the active label slides
  to it (220 ms OutCubic).
- **Controller pill:** height 46, `pill.dark` fill, `glass` hairline; the pad's own south button
  (28) or the d-pad when there is none, the pad's name (16 SemiBold, ≤ 280) over player 1's status
  (12 muted). It shows **player 1's** pad; Start opens the controller panel from it.
- **Clock:** time 34 Light, date 13 uppercase muted, right-aligned.

## Battery — `BatteryIcon.qml`

A pad's battery, when the system or the pad says (Windows.Gaming.Input through `gilrs`; the
DualSense and DUALSHOCK 4 from their own HID reports).

- An outline 1.9 × `size` wide (white 75%, stroke `size × 0.1`, radius `size × 0.24`) with a
  terminal, filled to the level.
- Fill: **#3ec46d** above 50%, `warningColor` to 20%, `errorColor` below; **charging** fills with
  the accent, draws a white bolt and pulses (0.55 ↔ 1, 900 ms InOutSine).
- The percentage (`0.8 × size`, SemiBold) only when the player turned it on (Settings → Controls),
  except in the controller panel's header, where it always shows.
- Nothing at all when the battery is unknown or the pad is wired.
- In the controller pill (16), the panel header (16) and each pad in the panel (15).

## Icon reel

A strip of the games' own `.mif` icons on an arc, turning with the cursor.

- 13 tiles; tile `k` sits at angle `(k − position) × 0.30` rad; `front = cos(angle)`.
- Height `84 × (0.98 chosen | 0.74) × (0.75 + 0.25·front)`; width = height × the **icon's own
  proportion** (clamped 0.8–2.2; 1.75 for text tiles) × `(0.55 + 0.45·front)`.
- Fill `#0b0d12`, icon edge to edge (`PreserveAspectCrop`), radius 8. Chosen: 3 px accent border,
  full opacity, and a 34×4 accent marker under it. Others: 1 px `glass.4` border, opacity
  `0.18 + 0.6·front²`.
- No icon → the title, 14 SemiBold, two lines, on `glass`.

## Stage and case

![](screens/favorites.jpg)

Five slots; the chosen cover in the middle and one on each side, the outer two only to fade in
and out during a scroll.

- `d = k − position`; zoom `1 / (1 + 0.40·|d|)`; base height 84% of the stage; every case stands
  on the **floor line** at 90% of the stage.
- Side cases rotate around Y by `−18° × d` (±32° max) and step out toward the edges, never past
  them.
- Opacity `1 − 0.38·|d|`, to 0 by 1.6 slots out. **No opacity animation on a slot**: during a
  scroll a slot starts showing the next game, and animating it made covers blink.
- **The case:** radius 8; cover cropped to fill; the gloss (white 22% → 3% at 38%, a hard edge at
  39%, a 16% shade at the bottom); a 5 px white-16% spine on the left; a drop shadow; a 30% floor
  reflection fading in 16 slices.
- **Chosen:** a 4 px accent ring 6 px out (radius 12) and the `accentGlow` halo behind.
- **Favorite:** a 46 px accent disc with `★`, 3 px `bg` border, on the top-right corner.
- When the user's Z-Wheel has a 3D slide for the game, the slide replaces the chosen cover once
  the cursor rests (350 ms) and crossfades with it.

## The wheel

The backdrop that names the theme: a large ring of notches behind the stage that turns **one
notch (3°) per game**.

- Diameter 1.8 × height, center 1.14 × height down — only its upper arc shows, around the covers.
- 120 notches: minor ones `text` at 16%, 2 px; every tenth a major one in accent at 55%, 4 px.
- Rims at 98.5% (10%), 80% and 62% (6%); 24 faint spokes between them.
- Drawn once on a `Canvas`; turning is `rotation = −3° × position`, free on the GPU.
- Behind it, an accent radial glow (30% → 10% at 45% → 0) centered at 47% height.

## Game info

The chosen game, in the bottom-left, readable from across the room.

- A 6 px accent bar, then the name (50 Bold, one line).
- Below: the age-rating image (46 tall) and the description (21, `muted`, line height 1.15, 3 lines).
- Right: the position (`04` 44 Light) over `/ 63` (22 `muted`), and a 180×4 progress bar.

## Footer

Prompts at 36 (`[A] Jogar` strong, `[Y] Detalhes`, `[X] Favoritar`, `[Select] Configurações`,
`[Start] Controle`), 40 apart, on the left; the Quick Menu combo at 30 in `muted` on the right.
Prompts for actions that cannot happen (no games) are hidden.

## Pill button

![](screens/details.jpg)

| Variant | Fill | Border | Label |
|---|---|---|---|
| Primary | accent | — | `accentText`, SemiBold |
| Outline | `glass.1` | 2 px accent | `text` |
| Ghost | `glass.1` | 2 px `glass.4` | `text` |

Height 72, radius full, a `PromptHint` at 40 inside with 32 px each side, 18 between buttons.
One primary per group, always first.

## Chip

Height 50 (44 in settings rows), radius full, `glass.2` fill and hairline, 19–20 SemiBold `text`,
18 px each side. An **accent chip** (accent fill, `accentText`) marks a state, like `★ Favoritos`.
Images that are themselves a label (the age rating) sit in the same row at the chip's height.

## Switch

72×38, radius full; track accent when on, `glass.4` when off (160 ms color); a white knob 30
across, 4 px inset, sliding 160 ms OutCubic. A switch shows state only — the row around it is
what takes the press.

## Volume bar

260×10 track (`glass.4`), accent fill to the value, the number after it as a chip. Steps of 5 (or
10 for interface sounds) with ←/→.

## Settings row

78 tall, radius 16, `surface` fill and `border` hairline at rest. Label 23 on the left, the value
on the right: a switch, a volume bar, a chip, or a path with `›` for actions. **Focused:** the
shared highlight (accentSoft fill, 3 px accent border) glides to it (180 ms), the label turns
SemiBold, and choice values grow `‹ ›` arrows in accent.

## Settings tabs

![](screens/settings.jpg)

Centered under the header, 64 tall: `[LB]` glyph (36), the categories — a Lucide icon (24) and a
label (21) each, 44 px of padding — and `[RB]`. The active tab sits on an accent pill that slides
and resizes to it (280 ms OutCubic); its icon and label turn `accentText`, Bold.

## Controller panel — `ControllerPanel.qml`

![](screens/controller-panel.jpg)

Opens with Start on player 1's pad, hanging under the controller pill.

- Card 600 wide, 104 from the top, 56 from the right, radius 22, `surfaceSolid`, a 22 px
  diamond pointing up at the pill.
- Header: a 72 px accent-soft disc with the guide glyph, the pad's name (24 Bold), its family,
  VID:PID and player-1 status (15 `muted`).
- Rows 58 tall, radius 12: console device, d-pad as analog, button icons, Quick Menu combo;
  then, under a `TROCAR CONTROLE` overline (14 Bold accent, tracking 2), the other pads with their
  own south glyph; last, a `›` link to the controller settings.
- Footer prompts at 28 and a one-line hint: Start on any pad makes it player 1's.
- Pops (see [`motion.md`](motion.md)); the screen behind dims to 35%.

## Details modal — `GameDetails.qml`

Opens with Y on a game.

- Card `min(width − 160, 1500)` × `min(height − 140, 760)`, radius 30, `surfaceSolid`, clipped.
- **The game's color:** its cover again, cropped over the right 70% at 16%, under a horizontal
  gradient from `surfaceSolid` (to 30%) to clear — the card takes the game's palette.
- **The case** at left, 56 in, full height minus 112, as on the stage (radius 14), with a 60 px
  favorite badge that pops in.
- **Content:** the name (54 Bold, 2 lines), a chip row (rating, `★ Favoritos`, size, ClassID),
  the description (23 `muted`, line height 1.18), the file path (15, 70%), and the pill buttons
  `[A] Jogar` (primary) · `[X] Favoritar/Desfavoritar` (outline) · `[B] Voltar` (ghost).
- The screen behind dims to 78%.

## Toast — `HtpcMain.qml`

A message at the top center, 20 below the safe area: height 44, radius full, `surfaceSolid`, a
2 px border in accent (or `errorColor`), 15 Bold `text`, gone after 2.6 s. Errors also play the
error cue. One line, past tense or a fact: "Alice adicionado aos favoritos".

## Empty state

Centered in the stage area: an optional accent symbol (the star, 120), one sentence (34
SemiBold), and the prompt that fixes it (`[X] Favorite um jogo em Todos`, `[Select]
Configurações`) in `muted`.

## Star burst

Marking a favorite: a `★` 220 px in accent, over the chosen cover, scales 0.3 → 1.7 (560 ms
OutCubic) while its opacity flashes to 95% (90 ms) and fades out (470 ms InQuad).
