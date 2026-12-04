# X-Wheel design system

X-Wheel is the built-in theme of `zeebx-htpc`, the 10-foot, gamepad-first Zeebx interface for TVs,
HTPCs, Steam Deck and Steam Big Picture. This folder describes how it looks, moves, sounds and
answers a controller, so that a new screen, a community theme or a change to an old one comes out
of the same system instead of being drawn from scratch.

It describes what is **built**: every number here is read from the code, and the screenshots in
[`screens/`](screens/) are the real interface, taken with `ZEEBX_HTPC_SNAPSHOT`. When the two
disagree, the code is right and this folder is stale — fix it in the same change.

![The library](screens/library.jpg)

## Principles

1. **Readable from the couch.** Everything is sized on a 1080p canvas and scaled by `u`; nothing
   on the library is under 12 px, body text is 21–23 px, and a focused thing is always marked by
   the accent *and* by size, weight or a ring — never by color alone.
2. **The controller in your hands.** Prompts show the buttons of the pad being used, drawn by
   [`gamepad-glyphs`](https://crates.io/crates/gamepad-glyphs). Start and Select belong to the shell on every
   screen, and a pad that is lost can never lock the interface.
3. **The games are the color.** The palette stays quiet — dark surfaces, one accent — and the art
   carries the color: covers on the stage, the chosen cover faint behind the details.
4. **Things arrive and leave.** Nothing appears or vanishes in one frame: panels pop out of what
   opened them, tabs slide past each other, the cursor glides. Opening has bounce, closing does
   not, and nothing animates for longer than half a second except a celebration.
5. **One action, one sound.** Every press that does something answers with a short sound, and a
   press that does nothing answers with the error cue.
6. **Ours.** The wheel is a Zeebx idea, not a copy of the console's Z-Wheel. What X-Wheel reads
   from the user's own Z-Wheel package (the stage backdrop, the opening, the 3D slides) is optional
   and always has a drawn fallback.

## Contents

| Document | What it covers |
|---|---|
| [`foundations.md`](foundations.md) | Color roles and palettes, typography, the `u` unit, the 1080p layout grid, spacing, radii, elevation, iconography |
| [`components.md`](components.md) | Every component: anatomy, states, measures, the QML that draws it |
| [`motion.md`](motion.md) | Durations, easings and choreography: the cursor spring, pop, slide, glide, launch |
| [`sound.md`](sound.md) | The cue vocabulary, when each plays, the files and their license |
| [`interaction.md`](interaction.md) | The 10-foot input model: commands, button roles, focus, player 1, screens |
| [`tokens.json`](tokens.json) | All of the above as design tokens (W3C draft format) |
| [`specimen.html`](specimen.html) | A visual specimen: open it in a browser |
| [`screens/`](screens/) | Reference screenshots at 1920×1080 |

## Where it lives in the code

| Part | File |
|---|---|
| The theme (library, reel, stage, wheel, tabs, footer) | [`frontends/htpc/qml/themes/xwheel/Main.qml`](../../../frontends/htpc/qml/themes/xwheel/Main.qml) |
| The shell (input dispatch, overlays, toasts, music) | [`frontends/htpc/qml/HtpcMain.qml`](../../../frontends/htpc/qml/HtpcMain.qml) |
| Settings | [`frontends/htpc/qml/HtpcSettings.qml`](../../../frontends/htpc/qml/HtpcSettings.qml) |
| Details modal | [`frontends/htpc/qml/GameDetails.qml`](../../../frontends/htpc/qml/GameDetails.qml) |
| Controller panel | [`frontends/htpc/qml/ControllerPanel.qml`](../../../frontends/htpc/qml/ControllerPanel.qml) |
| Button icons / prompts | [`ButtonGlyph.qml`](../../../frontends/htpc/qml/ButtonGlyph.qml), [`PromptHint.qml`](../../../frontends/htpc/qml/PromptHint.qml), [`gamepad-glyphs`](https://github.com/rebquaker/gamepad-glyphs) |
| Color roles and palettes | [`src/ui/htpc_themes.rs`](../../../src/ui/htpc_themes.rs) (`resolve_colors`) |
| Sounds and music | [`frontends/htpc/src/ui_audio.rs`](../../../frontends/htpc/src/ui_audio.rs) |
| Typeface | [`frontends/htpc/assets/fonts/`](../../../frontends/htpc/assets/fonts/) (Titillium Web, SIL OFL 1.1) |

## For community themes

A theme in `htpc-themes/<id>/` is free to look different; the contract it must honor is in
[`frontends/htpc/README.md`](../../../frontends/htpc/README.md). Reusing this system is the shortest
way to a theme that feels native: read the color roles from `htpc.*` (never hard-code a palette),
show prompts with `PromptHint`, give sound to actions with `htpc.playSound`, and size everything
in `u`.

## Name

The theme was first called "Z-Wheel HD". It is **X-Wheel** (id `xwheel`): its own design, inspired
by the idea of a wheel of games, not a reproduction of TecToy's interface. Settings that still
name `zwheel-hd` are read as `xwheel`.
