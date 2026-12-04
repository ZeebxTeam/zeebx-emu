# Zeebx HTPC (`zeebx-htpc`)

A dedicated 10-foot, gamepad-first frontend for living room TVs, HTPCs, Steam Deck, and Steam Big Picture / Gamescope.

It shares the same configuration folder, ROM library, saves, save states, and color palettes (`temas/`) with `zeebx-qt`, so you can install and switch between both binaries freely.

## Launching & Steam Integration

- **Open the HTPC library:**
  ```bash
  zeebx-htpc
  ```
- **Launch a game directly (Steam ROM Manager / ES-DE / Playnite):**
  ```bash
  zeebx-htpc "/path/to/game.zip"
  ```
  When launched with a ROM path, exiting the game from the Quick Menu closes `zeebx-htpc` cleanly so focus returns to Steam Big Picture or your launcher.

## Default Gamepad Controls

Any standard controller (Xbox, PlayStation, Nintendo, Steam Input) navigates the HTPC interface out of the box:

- **D-Pad / Left Stick:** Navigate
- **South (`A` / `✕`):** Play / Confirm / Save State
- **East (`B` / `○`):** Back / Resume
- **West (`X` / `□`):** Load State / Choose Folder
- **North (`Y` / `△`):** Game Details
- **L1 / R1 (`LB` / `RB`):** Switch Tabs / Settings Categories
- **Start (`Menu` / `Options`):** Make this controller player 1's; on player 1's controller, open the controller panel (also works in the Quick Menu, to recover a game whose controller was disconnected)
- **Select (`View` / `Share`):** Open HTPC Settings
- **Quick Menu in-game:** `L3 + R3` by default (configurable in *Settings → Controllers & HTPC* to `Start + Select` or `Guide / Home`, avoiding collisions with the Zeebo's `HOME` button)

## Community HTPC Themes (`htpc-themes/`)

The built-in default theme is **X-Wheel** (its design system: [`ui/design-system/xwheel`](../../ui/design-system/xwheel/README.md)). Extra themes (official or community-made) are discovered automatically in:

```text
<executable folder>/htpc-themes/<theme-id>/    # portable install
<config folder>/htpc-themes/<theme-id>/        # user themes
```

Each theme folder contains a `theme.json` manifest (format `1`) and a QML entry file:

```json
{
  "format": 1,
  "name": {
    "en": "My Theme",
    "pt-BR": "Meu Tema"
  },
  "description": {
    "en": "A custom 10-foot showcase for Zeebx HTPC."
  },
  "author": "Your Name",
  "version": "1.0.0",
  "entry": "Main.qml",
  "default_palette": "laranja",
  "palettes": {
    "custom_dark": {
      "name": { "en": "Custom Dark", "pt-BR": "Escuro Custom" },
      "dark": true,
      "background": "#10141c",
      "background_alt": "#1a2233",
      "surface": "#212b40",
      "border": "#4a5c7d",
      "text": "#eef3fa",
      "muted": "#93a3bd",
      "accent": "#ff6a2b"
    }
  }
}
```

### Theme QML Contract

Every theme is loaded inside the host shell (`HtpcMain.qml`) and receives:

- `property var library`: the `Library` model (`lines()`, `item(row)` — `title`, `cover`, `icon` (the game's own `.mif` icon, every game has one), `logo`, `rating`, `description`, `favorite` —, `toggleFavorite(row)`, `favoriteLines()`, `hasZWheel()`, `count`, `empty`, `onModelReset`)
- `PromptHint { buttons: ["south"]; text: "Play" }` and `ButtonGlyph { button: "start" }` (from `import zeebx.htpc`): the button icons **of the pad in the player's hands** — an Xbox A, a PlayStation ✕, a Nintendo B —, drawn by the [`gamepad-glyphs`](https://crates.io/crates/gamepad-glyphs) crate. Buttons are positions: `south`, `east`, `west`, `north`, `left_shoulder`, `right_shoulder`, `left_trigger`, `right_trigger`, `start`, `select`, `guide`, `dpad`, `left_stick_click`… `htpc.glyphFamily` is the detected family, `htpc.controllerName` the pad's name and `htpc.quickButtons` the Quick Menu combo's buttons. The text prompts (`promptOk`…) remain for places that need words.
- `htpc.playSound(cue)`: an interface sound — `move`, `navigate`, `tab`, `confirm`, `back`, `launch`, `open`, `toggle`, `error`, `pop`. Built-in sounds are synthesized; `htpc.setSound(cue, url)` replaces one with a WAV of the theme's (`Qt.resolvedUrl("move.wav")`), and the host restores the built-in ones when the theme changes. The background music plays in the library on its own.
- `property var htpc`: the `HtpcController` singleton exposing resolved per-theme colors (`bgColor`, `bgAltColor`, `surfaceColor`, `surfaceSolidColor`, `borderColor`, `textColor`, `mutedColor`, `accentColor`, `accentTextColor`, `accentSoftColor`, `accentGlowColor`, `reelBgColor`, `warningColor`, `errorColor`, `darkTheme`), controller prompts (`promptOk`, `promptBack`, `promptX`, `promptY`, `promptL1`, `promptR1`, `promptStart`, `promptSelect`, `promptQuick`), and `controllerStatus`
- `property var host`: shell actions (`launchGame(line)`, `launchZWheel()`, `openDetails(line)`, `openSettings()`, `showToast(msg, isError)`)
- `function handleCommand(code)`: receives unified gamepad/keyboard navigation codes (`0` Up, `1` Down, `2` Left, `3` Right, `4` Confirm, `5` Back, `6` ActionX, `7` ActionY, `8` TabPrev, `9` TabNext). Start and Select belong to the shell and never reach a theme: **Start** makes the pad that pressed it player 1's — or, on player 1's pad, opens the controller panel —, **Select** opens the settings

### Z-Wheel Assets in Themes

Zeebx ships **none** of the Z-Wheel's files. When a Z-Wheel is set in the settings or found in the ROM folder, themes can read its files straight from the user's package (a loose folder or a `.zip`; zipped files are extracted to the cache the first time they are asked for):

- `htpc.zwheelAvailable()`: whether a Z-Wheel package is set or was found
- `htpc.zwheelAsset(path)`: a `file://` URL for `path`, relative to the package's module folder (`mod/<id>/`), e.g. `"opening_low.gif"`, `"stage_background.bmp"`, `"transitions.png"`, `"sounds_bgdmusic1.mp3"`, `"assets/faq/pt/controls.jpg"`
- `htpc.zwheelGameAsset(line, name)`: a file in the Z-Wheel's folder for the game at library row `line`: `"boxartlg.jpg"`, `"boxart.bmp"`, `"rating.jpg"`, `"description_pt.txt"`
- `htpc.zwheelSceneAsset(line, name)`: a file in the game's 3D stage scene, for the featured games that have one: `"slidemodel.qxm"`, `"slideanim.qxa"`, `"slidebanner.qxt"`

Each returns an empty string when the file (or the Z-Wheel) is not there, and names ignore case, as on the console. A theme must always have a fallback for the empty case. The built-in X-Wheel theme uses the stage backdrop behind the wheel and plays the opening once on start (any button skips it).

- `htpc.zwheelSceneFolder(line)`: the game's stage scene folder, for a `ZWheelScene`; empty when it has none

**`ZWheelScene`** (from `import zeebx`) draws a Z-Wheel 3D scene live, over whatever is behind it:

```qml
ZWheelScene {
    id: scene
    folder: htpc.zwheelSceneFolder(line)            // "" = the module folder
    model: folder !== "" ? "slidemodel.qxm" : ""   // the stage: "stage_top_model.qxm"
    animation: folder !== "" ? "slideanim.qxa" : "" // the stage: "stage_top_anim.qxa"
    pixelRatio: Screen.devicePixelRatio
    visible: ready
    FrameAnimation { running: true; onTriggered: scene.advance(frameTime) }
}
```

Properties: `fps` (30), `playing`, `yaw`/`pitch` in degrees and `zoom` (1 = framed whole) for the camera; read-only `ready`, `frames` and `error`. Keep calling `advance(seconds)` after clearing `model`: that call is what takes the old picture off. The camera and the lighting are Zeebx's own for now, not yet the Z-Wheel's — see `docs/implementation/33-qx-formats.md`.

See [`qml/themes/xwheel/Main.qml`](qml/themes/xwheel/Main.qml) as the complete reference implementation. If an external theme fails to load, `zeebx-htpc` automatically falls back to `xwheel` so the user is never locked out.

### Per-Theme Color Configuration

Color palette and accent choices are stored per HTPC theme under `htpc.theme_colors` in `settings.json`. Each theme can use its own `theme.json` palettes, follow the global Zeebx color theme, or use any palette from `temas/*.json` — plus an optional accent color override.

## Screenshots for themes and docs

`ZEEBX_HTPC_SNAPSHOT=shot.png` opens a 1920×1080 window, plays the command codes in `ZEEBX_HTPC_SNAPSHOT_SCRIPT` (comma-separated, one every 400 ms — `0,3,3` skips the opening and moves right twice), saves the window and quits. It works offscreen:

```bash
QT_QPA_PLATFORM=offscreen ZEEBX_HTPC_SNAPSHOT=shot.png ZEEBX_HTPC_SNAPSHOT_SCRIPT=0,3 ./target/release/zeebx-htpc
```

On Windows the offscreen platform has no fonts unless `QT_QPA_FONTDIR=C:/Windows/Fonts` is set.

## Building & Testing

```bash
cargo build --release --locked -p zeebx-htpc
cargo test  --release --locked -p zeebx-htpc
QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 timeout 8 ./target/release/zeebx-htpc
```
