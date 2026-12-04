# 32 — HTPC frontend (`zeebx-htpc`)

A dedicated 10-foot, gamepad-first standalone binary for living room TVs, HTPCs, Steam Deck, and
Steam Big Picture / Gamescope.

## Why a separate binary sharing the same `qt-core` bridge

`zeebx-qt` is a desktop interface with a menu bar, toolbar, separate auxiliary windows
(`SettingsWindow`, `SavesWindow`, `LogWindow`) and OS file dialogs (`rfd`). Inside Steam Big
Picture and Gamescope, secondary windows and native file pickers lose focus or never appear.

Keeping `zeebx-htpc` as its own workspace binary (`frontends/htpc`, binary `zeebx-htpc`) while
extracting the Rust/C++ Qt Quick bridge into `frontends/qt-core` (`zeebx-qt-core`) gives three
properties:

1. **Zero bridge duplication.** Both `zeebx-qt` and `zeebx-htpc` share the same `GameScreen`,
   offscreen shared OpenGL context, `Library`, `SettingsModel`, `Language`, `Theme` and
   `image://zeebx/…` image provider (extended with `image://zeebx/slot/<serial>/<slot>` for live
   RGB565 save-state thumbnails).
2. **Shared profile on disk.** Both binaries read and write the same `settings.json`, ROM library,
   saves, save states and `temas/` color palettes. HTPC-only choices live under `Settings::htpc`
   (`#[serde(default)]`) so `zeebx-qt` preserves them untouched and `zeebx-htpc` never overwrites
   the desktop window geometry.
3. **Launcher-ready CLI.** `zeebx-htpc` opens the fullscreen library; `zeebx-htpc <rom>` jumps
   straight into fullscreen play and exits cleanly when the game closes, returning focus to Steam
   or a frontend launcher.

## Fixed shell vs. pluggable QML themes

`HtpcMain.qml` keeps the critical host responsibilities inside the binary: the fullscreen window,
zero-copy `GameScreen`, in-game `QuickMenu`, 100% gamepad `HtpcSettings`, in-app `FolderPicker`
(replacing `rfd`), and automatic fallback recovery.

The showcase itself is loaded through a `Loader` from either the built-in **`xwheel`** theme (X-Wheel,
`qml/themes/xwheel/Main.qml`; design system in `ui/design-system/xwheel/`) or any valid folder under:

```text
<executable folder>/htpc-themes/<id>/theme.json
<config>/htpc-themes/<id>/theme.json
```

If an external community theme fails to parse or load, `HtpcMain.qml` falls back to `xwheel`
and displays a toast notice so the user can never be locked out.

## Per-theme color configuration

Color settings are stored per HTPC theme under `htpc.theme_colors.<theme_id>` (`palette` and
optional `accent`). Each HTPC theme can use:

- its own palettes declared in `theme.json` (e.g. `xwheel`'s built-in `zeebo_classic`),
- the global Zeebx color theme (`settings.theme`), or
- any color theme from `temas/*.json` (factory or user-provided),

plus an optional accent override (`#rrggbb`) with automatic contrast text calculation.

## The Z-Wheel's files, read from the user's package

Themes can show what the Z-Wheel shows — the opening GIF, the stage backdrop, the large box art,
the music — but those files are TecToy's and do not ship with Zeebx. `zeebx::ui::zwheel_assets`
resolves them from the package the emulator already uses (the configured one, or the one found
in the ROM folder) and `HtpcController` hands QML a `file://` URL, or an empty string when there
is no Z-Wheel or no such file: every theme needs a fallback.

QML only loads images, GIFs and sounds from a URL, not from bytes, and an `image://` provider
would cover images but not `AnimatedImage` or audio. So a loose package is served in place, and a
zipped one has each file extracted on first request into `cache/z-wheel-assets/<stamp>/`, where the
stamp hashes the zip's path, size and date: replacing or swapping the Z-Wheel never serves the old
one's files, and the previous stamp's folder is removed when the new one is opened.

Paths are relative to the module folder (`mod/<id>/`) and ignore case, as the console's file
system does — the package itself refers to `Wheel_t.qxt` as `wheel_t.qxt`. Paths that climb out of
the module folder are refused, including the `mif/` that sits beside it in the zip.

The 3D scenes (`.qxm` models, `.qxa` animations, `.qxt` textures) are listed per game through
`GameEntry::scene` and drawn by `ZWheelScene`, a `FrameItem` like `GameScreen`: the scene is read
with `video::qx`, drawn by its `SceneRenderer` in the offscreen GL context the game rasterizer uses
(created on demand if no game opened yet), and handed to Qt Quick as a premultiplied texture over
whatever is behind the item. Like the Z-Wheel, the X-Wheel theme shows a featured game's slide
**instead of** its cover. The format and what is still unknown — camera, lighting, frame rate —
are in [33-qx-formats.md](33-qx-formats.md).

## Why HTPC navigation reads gamepads directly

`zeebx::ui::navigation` reads the mapped `Pad`s of enabled console ports, which is right for a
desktop library whose keyboard and ports are already configured. On a fresh HTPC or Steam Deck, a
controller must navigate every screen immediately — including picking the ROMs folder on first
launch — before any console port is configured. `frontends/htpc/src/htpc_input.rs` therefore
polls standard controller buttons directly across all connected gamepads and watches the
configurable Quick Menu combo (`L3 + R3`, `Start + Select`, or `Guide`) without colliding with
the Zeebo's `HOME` button.

## Button prompts that follow the pad

The prompts show the buttons of the pad in the player's hands, not of a pad chosen once in the
settings. `Gamepads::last_used` is the pad that sent the last button press or stick push (the first
connected before anyone touches one), and the [`gamepad-glyphs`](https://crates.io/crates/gamepad-glyphs)
crate tells its family from the USB IDs and the name. The icons are drawn by that crate as SVG and
rasterized by `zeebx-qt-core` at the size they are shown: `image://zeebx/glyph/<family>/<button>/<px>`.

The crate lives in its own repository ([rebquaker/gamepad-glyphs](https://github.com/rebquaker/gamepad-glyphs))
and is consumed from crates.io: nothing in it depends on Zeebx. The Z-Pad, which only Zeebx knows,
is drawn by `zeebx-qt-core` with the crate's `badge`.

Steam Input hides the real pad behind a virtual Xbox 360 one; on a Steam Deck (`SteamDeck=1`)
the HTPC shows the Deck's buttons, anywhere else the Xbox layout.

## Interface sounds and music

`frontends/htpc/src/ui_audio.rs` opens a `cpal` stream of its own: the library makes sounds with no
game open, when the emulator's stream does not exist. The cues are Kenney's "Interface Sounds"
(CC0, `frontends/htpc/assets/sounds/`), decoded when it opens with the decoder the games' music
uses, and brought to one loudness; the panels' pop is synthesized. A theme may replace any cue
with a WAV, OGG or MP3 of its own. The Z-Wheel's own sounds are not used: they are TecToy's.

The background music (`frontends/htpc/assets/music/`, royalty-free) is embedded and **streamed**:
four minutes decoded at once would be some 85 MB of `f32`. A thread decodes a second ahead and
loops it; it fades out during a game and while another window has the focus, and resumes where it
stopped. The stream is closed before `main` returns: dropped in the thread-local's destructor, it
ran inside `ExitProcess` on Windows and `cpal`'s join of its already-ended thread panicked.

## The guide button on Windows

`gilrs`'s Windows backend, Windows.Gaming.Input, never reports the guide button — its `Gamepad`
has none; Windows keeps it for the Game Bar. `Gamepads::any_active` reads it for the `Mode`
source through `XInputGetStateEx` (ordinal 100 of `xinput1_4.dll`, what SDL and Steam use), so the
"Guide" Quick Menu shortcut works with XInput pads. The Game Bar still opens on the same press
unless "Open Xbox Game Bar using this button on a controller" is off in Windows' settings.

## DualSense and DUALSHOCK 4 on Windows

Windows.Gaming.Input, which `gilrs` reads on Windows, does not list them: with a DualSense paired
over Bluetooth, a probe calling `RawGameController::RawGameControllers` directly returned only the
XInput pad. Windows sees the pad as a HID game controller, and a plain process can open it and
read its reports (Steam open or not). `src/input/sony.rs` lists the Sony HID devices every two
seconds and reads each one in a thread of its own; `Gamepads` puts them after the `gilrs` pads,
under the same button and axis names, so ports, bindings, capture and the HTPC see them like any
other pad. The report layouts read are the DualSense's (USB `0x01`, Bluetooth `0x31`) and the
DUALSHOCK 4's (USB `0x01`, Bluetooth `0x11`, and the DualSense's own Bluetooth `0x01` before
anything switches it to the full mode). Motion, touchpad, lights and rumble are not read or sent.

## X-Wheel, not Z-Wheel HD

The built-in theme was first called Z-Wheel HD. It became **X-Wheel** (id `xwheel`) so it reads
as Zeebx's own design rather than a copy of TecToy's interface; what it still takes from the user's
Z-Wheel package (the stage backdrop, the opening, the 3D slides) is optional and named as such.
A settings file with the old id `zwheel-hd` is read as `xwheel`, colors included
(`Settings::adopt_legacy_htpc_theme`).
