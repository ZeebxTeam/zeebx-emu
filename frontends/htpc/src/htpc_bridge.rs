//! QML bridge objects specific to `zeebx-htpc`:
//!
//! - [`qobject::HtpcController`] (singleton `HtpcController`): exposes the active HTPC theme,
//!   per-theme resolved color tokens, controller button prompts, gamepad navigation polling,
//!   Quick Menu actions and HTPC settings.
//! - [`qobject::FolderBrowser`]: 100% gamepad-navigable filesystem directory picker so the HTPC
//!   interface never needs an OS mouse/keyboard file dialog (`rfd`).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    extern "RustQt" {
        /// Singleton controller exposing HTPC themes, per-theme colors, button prompts, gamepad
        /// polling and Quick Menu helpers to both the host shell and community QML themes.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, theme_id, cxx_name = "themeId")]
        #[qproperty(QString, theme_name, cxx_name = "themeName")]
        #[qproperty(QString, theme_url, cxx_name = "themeUrl")]
        #[qproperty(i32, theme_version, cxx_name = "themeVersion")]
        #[qproperty(bool, dark_theme, cxx_name = "darkTheme")]
        #[qproperty(QString, bg_color, cxx_name = "bgColor")]
        #[qproperty(QString, bg_alt_color, cxx_name = "bgAltColor")]
        #[qproperty(QString, surface_color, cxx_name = "surfaceColor")]
        #[qproperty(QString, surface_solid_color, cxx_name = "surfaceSolidColor")]
        #[qproperty(QString, border_color, cxx_name = "borderColor")]
        #[qproperty(QString, text_color, cxx_name = "textColor")]
        #[qproperty(QString, muted_color, cxx_name = "mutedColor")]
        #[qproperty(QString, accent_color, cxx_name = "accentColor")]
        #[qproperty(QString, accent_text_color, cxx_name = "accentTextColor")]
        #[qproperty(QString, accent_soft_color, cxx_name = "accentSoftColor")]
        #[qproperty(QString, accent_glow_color, cxx_name = "accentGlowColor")]
        #[qproperty(QString, reel_bg_color, cxx_name = "reelBgColor")]
        #[qproperty(QString, warning_color, cxx_name = "warningColor")]
        #[qproperty(QString, error_color, cxx_name = "errorColor")]
        #[qproperty(QString, prompt_ok, cxx_name = "promptOk")]
        #[qproperty(QString, prompt_back, cxx_name = "promptBack")]
        #[qproperty(QString, prompt_x, cxx_name = "promptX")]
        #[qproperty(QString, prompt_y, cxx_name = "promptY")]
        #[qproperty(QString, prompt_l1, cxx_name = "promptL1")]
        #[qproperty(QString, prompt_r1, cxx_name = "promptR1")]
        #[qproperty(QString, prompt_start, cxx_name = "promptStart")]
        #[qproperty(QString, prompt_select, cxx_name = "promptSelect")]
        #[qproperty(QString, prompt_quick, cxx_name = "promptQuick")]
        #[qproperty(i32, overscan_percent, cxx_name = "overscanPercent")]
        #[qproperty(QString, controller_status, cxx_name = "controllerStatus")]
        #[qproperty(QString, controller_name, cxx_name = "controllerName")]
        #[qproperty(QString, glyph_family, cxx_name = "glyphFamily")]
        #[qproperty(QStringList, quick_buttons, cxx_name = "quickButtons")]
        #[qproperty(i32, battery_level, cxx_name = "batteryLevel")]
        #[qproperty(QString, battery_state, cxx_name = "batteryState")]
        #[qproperty(bool, battery_percent_shown, cxx_name = "batteryPercentShown")]
        #[qproperty(QString, active_game_title, cxx_name = "activeGameTitle")]
        #[qproperty(QString, active_game_cover, cxx_name = "activeGameCover")]
        #[qproperty(i32, slot_serial, cxx_name = "slotSerial")]
        #[qproperty(QString, fallback_notice, cxx_name = "fallbackNotice")]
        type HtpcController = super::HtpcControllerRust;

        /// Polls all connected gamepads and returns HTPC command codes (see `htpc_input.rs`).
        #[qinvokable]
        #[cxx_name = "pollCommands"]
        fn poll_commands(
            self: Pin<&mut HtpcController>,
            in_game: bool,
            quick_menu_open: bool,
        ) -> QList_i32;

        /// Mutes held buttons across screen transitions so a press never leaks to the next screen.
        #[qinvokable]
        #[cxx_name = "muteNavigation"]
        fn mute_navigation(self: &HtpcController);

        /// Theme selection and community theme discovery (`htpc-themes/`).
        #[qinvokable]
        #[cxx_name = "themeNames"]
        fn theme_names(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "currentThemeIndex"]
        fn current_theme_index(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "selectTheme"]
        fn select_theme(self: Pin<&mut HtpcController>, index: i32);

        #[qinvokable]
        #[cxx_name = "reloadThemes"]
        fn reload_themes(self: Pin<&mut HtpcController>);

        #[qinvokable]
        #[cxx_name = "themesDir"]
        fn themes_dir(self: &HtpcController) -> QString;

        /// Per-theme palette and accent color selection.
        #[qinvokable]
        #[cxx_name = "paletteLabels"]
        fn palette_labels(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "currentPaletteIndex"]
        fn current_palette_index(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "selectPalette"]
        fn select_palette(self: Pin<&mut HtpcController>, index: i32);

        #[qinvokable]
        #[cxx_name = "accentLabels"]
        fn accent_labels(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "currentAccentIndex"]
        fn current_accent_index(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "selectAccent"]
        fn select_accent(self: Pin<&mut HtpcController>, index: i32);

        /// Called by the host shell if an external theme QML fails to load in `Loader`.
        #[qinvokable]
        #[cxx_name = "fallbackToDefault"]
        fn fallback_to_default(self: Pin<&mut HtpcController>, failed_name: &QString);

        /// Button prompt style, Quick Menu combo and TV overscan.
        #[qinvokable]
        #[cxx_name = "promptLabels"]
        fn prompt_labels(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "currentPromptIndex"]
        fn current_prompt_index(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "selectPrompt"]
        fn select_prompt(self: Pin<&mut HtpcController>, index: i32);

        #[qinvokable]
        #[cxx_name = "quickComboLabels"]
        fn quick_combo_labels(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "currentQuickComboIndex"]
        fn current_quick_combo_index(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "selectQuickCombo"]
        fn select_quick_combo(self: Pin<&mut HtpcController>, index: i32);

        #[qinvokable]
        #[cxx_name = "setOverscan"]
        fn set_overscan(self: Pin<&mut HtpcController>, percent: i32);

        /// ROMs directory helpers (used by Onboarding and in-app FolderPicker).
        #[qinvokable]
        #[cxx_name = "hasRomsDir"]
        fn has_roms_dir(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "romsDir"]
        fn roms_dir(self: &HtpcController) -> QString;

        #[qinvokable]
        #[cxx_name = "setRomsDir"]
        fn set_roms_dir(self: &HtpcController, path: &QString);

        /// In-game Quick Menu helpers.
        #[qinvokable]
        #[cxx_name = "refreshActiveGame"]
        fn refresh_active_game(self: Pin<&mut HtpcController>);

        #[qinvokable]
        #[cxx_name = "setPaused"]
        fn set_paused(self: &HtpcController, paused: bool);

        #[qinvokable]
        #[cxx_name = "port0DeviceLabel"]
        fn port0_device_label(self: &HtpcController) -> QString;

        #[qinvokable]
        #[cxx_name = "togglePort0Device"]
        fn toggle_port0_device(self: Pin<&mut HtpcController>) -> QString;

        #[qinvokable]
        #[cxx_name = "port0DpadToAxes"]
        fn port0_dpad_to_axes(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "togglePort0DpadToAxes"]
        fn toggle_port0_dpad_to_axes(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "scalingLabel"]
        fn scaling_label(self: &HtpcController) -> QString;

        #[qinvokable]
        #[cxx_name = "cycleScaling"]
        fn cycle_scaling(self: &HtpcController) -> QString;

        #[qinvokable]
        #[cxx_name = "bumpSlotSerial"]
        fn bump_slot_serial(self: Pin<&mut HtpcController>);

        #[qinvokable]
        #[cxx_name = "slotHasThumbnail"]
        fn slot_has_thumbnail(self: &HtpcController, slot: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "syncAfterGlobalChange"]
        fn sync_after_global_change(self: Pin<&mut HtpcController>);

        /// Whether a Z-Wheel package is set or was found: the `zwheel*` URLs below can only be
        /// non-empty when it is.
        #[qinvokable]
        #[cxx_name = "zwheelAvailable"]
        fn zwheel_available(self: &HtpcController) -> bool;

        /// A `file://` URL for the Z-Wheel's file at `path`, relative to its module folder
        /// (`opening_low.gif`, `stage_background.bmp`, `assets/...`), or an empty string.
        #[qinvokable]
        #[cxx_name = "zwheelAsset"]
        fn zwheel_asset(self: &HtpcController, path: &QString) -> QString;

        /// A `file://` URL for `name` in the Z-Wheel's folder for the game at library row `line`
        /// (`boxartlg.jpg`, `boxart.bmp`, `rating.jpg`, `description_pt.txt`), or an empty string.
        #[qinvokable]
        #[cxx_name = "zwheelGameAsset"]
        fn zwheel_game_asset(self: &HtpcController, line: i32, name: &QString) -> QString;

        /// Like `zwheelGameAsset`, in the game's stage scene folder (`slidemodel.qxm`,
        /// `slideanim.qxa`, the `.qxt` textures). Only the featured games have one.
        #[qinvokable]
        #[cxx_name = "zwheelSceneAsset"]
        fn zwheel_scene_asset(self: &HtpcController, line: i32, name: &QString) -> QString;

        /// The game's stage scene folder, relative to the Z-Wheel's module folder, for a
        /// `ZWheelScene`'s `folder` (with `slidemodel.qxm` and `slideanim.qxa`). Empty when the
        /// game has no scene.
        #[qinvokable]
        #[cxx_name = "zwheelSceneFolder"]
        fn zwheel_scene_folder(self: &HtpcController, line: i32) -> QString;

        /// `ZEEBX_HTPC_SNAPSHOT`: where to save a picture of the window and quit, empty for a
        /// normal run. For theme authors and for the documentation's screenshots.
        #[qinvokable]
        #[cxx_name = "snapshotPath"]
        fn snapshot_path(self: &HtpcController) -> QString;

        /// `ZEEBX_HTPC_SNAPSHOT_SCRIPT`: the command codes to dispatch before the snapshot,
        /// comma-separated (`3,3,7` = right, right, details).
        #[qinvokable]
        #[cxx_name = "snapshotScript"]
        fn snapshot_script(self: &HtpcController) -> QList_i32;

        /// Start pressed: the pad that pressed it becomes player 1's. 1 when it just did, 0 when
        /// it already was (the shell then opens the controller panel), -1 when no pad pressed
        /// it (the keyboard).
        #[qinvokable]
        #[cxx_name = "claimPrimary"]
        fn claim_primary(self: Pin<&mut HtpcController>) -> i32;

        /// The connected controllers' names, as a port stores them.
        #[qinvokable]
        #[cxx_name = "padNames"]
        fn pad_names(self: &HtpcController) -> QStringList;

        /// Each connected controller's family, readable ("Xbox 360"), in `padNames` order.
        #[qinvokable]
        #[cxx_name = "padKinds"]
        fn pad_kinds(self: &HtpcController) -> QStringList;

        /// Each connected controller's glyph family (`xbox_360`…), for `ButtonGlyph`s of its own.
        #[qinvokable]
        #[cxx_name = "padGlyphFamilies"]
        fn pad_glyph_families(self: &HtpcController) -> QStringList;

        /// The `padNames` index of the controller of `port` (0 = player 1): -2 when the port
        /// follows the first connected one (player 1) or is off (player 2), -1 when its
        /// controller is not connected.
        #[qinvokable]
        #[cxx_name = "playerPad"]
        fn player_pad(self: &HtpcController, port: i32) -> i32;

        /// Gives `port` the controller at `index` of `padNames`; a negative `index` puts player 1
        /// back on the first connected controller and turns player 2 off.
        #[qinvokable]
        #[cxx_name = "setPlayerPad"]
        fn set_player_pad(self: Pin<&mut HtpcController>, port: i32, index: i32);

        /// Each connected controller's battery, in `padNames` order, as `"<state>:<level>"`
        /// (see `batteryState` and `batteryLevel`).
        #[qinvokable]
        #[cxx_name = "padBatteries"]
        fn pad_batteries(self: &HtpcController) -> QStringList;

        #[qinvokable]
        #[cxx_name = "toggleBatteryPercent"]
        fn toggle_battery_percent(self: Pin<&mut HtpcController>);

        /// Whether the DualSense / DUALSHOCK 4 light bar follows the theme's accent color.
        #[qinvokable]
        #[cxx_name = "controllerLight"]
        fn controller_light(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "toggleControllerLight"]
        fn toggle_controller_light(self: Pin<&mut HtpcController>);

        /// Player 1's controller, in a line: "Xbox 360 · 2dc8:310b".
        #[qinvokable]
        #[cxx_name = "primaryPadInfo"]
        fn primary_pad_info(self: &HtpcController) -> QString;

        /// Plays an interface sound: `move`, `navigate`, `tab`, `confirm`, `back`, `launch`,
        /// `open`, `toggle` or `error`. Silent when the sounds are off.
        #[qinvokable]
        #[cxx_name = "playSound"]
        fn play_sound(self: &HtpcController, name: &QString);

        /// Replaces a sound with a WAV file (a `file://` URL or a path); an empty `url` goes
        /// back to the built-in one. False when the file could not be read.
        #[qinvokable]
        #[cxx_name = "setSound"]
        fn set_sound(self: &HtpcController, name: &QString, url: &QString) -> bool;

        /// Every sound back to the built-in one: the host calls it when the theme changes.
        #[qinvokable]
        #[cxx_name = "resetSounds"]
        fn reset_sounds(self: &HtpcController);

        /// Whether the background music should be playing now (the library is on screen). It
        /// still follows the music setting.
        #[qinvokable]
        #[cxx_name = "setMusicActive"]
        fn set_music_active(self: &HtpcController, active: bool);

        #[qinvokable]
        #[cxx_name = "uiSoundsOn"]
        fn ui_sounds_on(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "toggleUiSounds"]
        fn toggle_ui_sounds(self: &HtpcController);

        #[qinvokable]
        #[cxx_name = "uiSoundVolume"]
        fn ui_sound_volume(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "setUiSoundVolume"]
        fn set_ui_sound_volume(self: &HtpcController, percent: i32);

        #[qinvokable]
        #[cxx_name = "musicOn"]
        fn music_on(self: &HtpcController) -> bool;

        #[qinvokable]
        #[cxx_name = "toggleMusic"]
        fn toggle_music(self: &HtpcController);

        #[qinvokable]
        #[cxx_name = "musicVolume"]
        fn music_volume(self: &HtpcController) -> i32;

        #[qinvokable]
        #[cxx_name = "setMusicVolume"]
        fn set_music_volume(self: &HtpcController, percent: i32);
    }

    impl cxx_qt::Initialize for HtpcController {}

    extern "RustQt" {
        /// Gamepad-driven directory browser so the HTPC UI never needs an OS mouse dialog.
        #[qobject]
        #[qml_element]
        #[qproperty(QString, current_path, cxx_name = "currentPath")]
        #[qproperty(QStringList, entries)]
        #[qproperty(i32, rom_count, cxx_name = "romCount")]
        #[qproperty(bool, has_parent, cxx_name = "hasParent")]
        type FolderBrowser = super::FolderBrowserRust;

        /// Opens the browser at `initial` (falls back to ROMs dir, home dir, or root).
        #[qinvokable]
        fn open(self: Pin<&mut FolderBrowser>, initial: &QString);

        /// Enters the directory at `index` (index 0 is parent when `hasParent` is true).
        #[qinvokable]
        fn enter(self: Pin<&mut FolderBrowser>, index: i32);

        /// Navigates up to the parent directory.
        #[qinvokable]
        #[cxx_name = "goUp"]
        fn go_up(self: Pin<&mut FolderBrowser>);
    }
}

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Instant;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QStringList};

use gamepad_glyphs::{Button, Family};
use zeebx::input::bindings::Device;
use zeebx::input::gamepads::{Battery, PadInfo};
use zeebx::ui::htpc_themes::{
    self, ACCENT_PRESETS, DEFAULT_THEME_ID, HtpcTheme, PaletteOption, ResolvedColors,
};
use zeebx::ui::settings::{PromptStyle, QuickMenuCombo, Scaling};
use zeebx_qt_core::emu_core;

use crate::htpc_input::{self, HtpcNavigation};
use crate::ui_audio::{self, Cue, UiAudio};

struct HtpcRuntime {
    themes: Vec<HtpcTheme>,
    navigation: HtpcNavigation,
    last_pad_check: Option<Instant>,
    /// The interface's sound output, opened on the first sound; `None` without a device.
    audio: Option<UiAudio>,
    audio_opened: bool,
    /// Whether the library asked for the music (it is on screen).
    music_wanted: bool,
}

impl HtpcRuntime {
    fn new() -> Self {
        Self {
            themes: htpc_themes::load(&htpc_themes::dirs()),
            navigation: HtpcNavigation::default(),
            last_pad_check: None,
            audio: None,
            audio_opened: false,
            music_wanted: false,
        }
    }
}

thread_local! {
    static HTPC: RefCell<Option<HtpcRuntime>> = const { RefCell::new(None) };
}

fn with_htpc<T>(f: impl FnOnce(&mut HtpcRuntime) -> T) -> T {
    HTPC.with(|cell| {
        let mut guard = cell.borrow_mut();
        f(guard.get_or_insert_with(HtpcRuntime::new))
    })
}

/// Runs `f` on the sound output, opening it the first time, with the volumes of the settings.
/// `f`'s second argument is whether the music should be heard now.
fn with_audio(f: impl FnOnce(&mut UiAudio, bool)) {
    let (effects, music, music_on) = emu_core::with(|core| {
        let htpc = &core.settings.htpc;
        let effects = if htpc.ui_sounds { ui_audio::gain(htpc.ui_sound_volume) } else { 0.0 };
        (effects, ui_audio::gain(htpc.music_volume), htpc.music)
    });
    with_htpc(|rt| {
        if !rt.audio_opened {
            rt.audio_opened = true;
            rt.audio = UiAudio::open();
        }
        let play = music_on && rt.music_wanted;
        if let Some(audio) = &mut rt.audio {
            audio.set_volumes(effects, music);
            f(audio, play);
        }
    });
}

/// Closes the interface's sound output. **Before `main` returns**, not in the thread-local's
/// destructor: that one runs inside `ExitProcess` on Windows, after the system has already ended
/// the audio thread `cpal` joins when its stream drops — and the join panics.
pub fn shutdown_audio() {
    with_htpc(|rt| {
        rt.audio = None;
        rt.music_wanted = false;
    });
}

/// The theme's own sounds go with it: the next theme starts from the built-in ones. Called before
/// the new theme's URL is set, because the theme sets its sounds as it loads.
fn reset_theme_sounds() {
    with_htpc(|rt| {
        if let Some(audio) = &rt.audio {
            audio.reset();
        }
    });
}

/// Takes the pad `name` away from every port but `keep`: one pad, one player. Player 1 goes back
/// to the first connected pad; any other port is switched off.
fn release_elsewhere(core: &mut emu_core::Core, keep: usize, name: &str) {
    for port in 0..zeebx::input::PORTS {
        if port == keep {
            continue;
        }
        let player = core.settings.controls.player_mut(port);
        if player.device.as_deref() == Some(name) {
            player.device = None;
            player.enabled = port == 0;
        }
    }
}

fn active_theme_from<'a>(themes: &'a [HtpcTheme], id: &str) -> &'a HtpcTheme {
    themes
        .iter()
        .find(|t| t.id == id)
        .or_else(|| themes.iter().find(|t| t.id == DEFAULT_THEME_ID))
        .unwrap_or(&themes[0])
}

struct Snapshot {
    theme_id: String,
    theme_name: String,
    theme_url: String,
    colors: ResolvedColors,
    prompts: PromptStyle,
    quick_combo: QuickMenuCombo,
    overscan: i32,
    pad: PadState,
}

fn build_snapshot() -> Snapshot {
    let (
        wanted_id,
        per_theme,
        global_theme,
        zeebx_themes,
        lang,
        prompts,
        quick_combo,
        overscan,
        pad,
    ) = emu_core::with(|core| {
        let id = core.settings.htpc.theme.clone();
        let per = core.settings.htpc.theme_colors.get(&id).cloned();
        let pad = pad_state(core);
        (
            id,
            per,
            core.settings.theme.clone(),
            core.themes.clone(),
            core.catalog.current().to_string(),
            core.settings.htpc.prompts,
            core.settings.htpc.quick_menu,
            core.settings.htpc.overscan_percent.min(8) as i32,
            pad,
        )
    });

    with_htpc(|rt| {
        let theme = active_theme_from(&rt.themes, &wanted_id);
        let colors = htpc_themes::resolve_colors(
            theme,
            per_theme.as_ref(),
            global_theme.as_deref(),
            &zeebx_themes,
        );
        Snapshot {
            theme_id: theme.id.clone(),
            theme_name: theme.name(&lang).to_string(),
            theme_url: theme.entry_url.clone(),
            colors,
            prompts,
            quick_combo,
            overscan,
            pad,
        }
    })
}

/// The pad in the player's hands, as the prompts and the controller pill show it.
struct PadState {
    /// "P1 · Dragon", or the "no controller" notice.
    status: String,
    /// The controller's name, empty without one.
    name: String,
    /// The family of `image://zeebx/glyph/<family>/…`: a `gamepad-glyphs` id, or `zpad`.
    family: String,
    /// Player 1's pad's battery.
    battery: Battery,
}

fn pad_state(core: &mut emu_core::Core) -> PadState {
    core.host_input.gamepads.poll();
    let pad = core.host_input.gamepads.last_used();
    // The pill shows player 1's controller: the one the game will read.
    let pads = core.host_input.gamepads.pads();
    let primary = match core.settings.controls.player(0).and_then(|p| p.device.clone()) {
        Some(name) => pads.iter().find(|(n, _)| *n == name).cloned(),
        None => pads.first().cloned(),
    };
    let status = match (&pad, &primary) {
        (None, _) => core.catalog.get("htpc.status.no_pad").to_string(),
        // Player 1's controller is gone: the game would get nothing from it.
        (Some(_), None) => core.catalog.get("htpc.status.p1_missing").to_string(),
        (Some(_), Some(_)) => {
            let dev = match core.port0_device() {
                Device::Boomerang => "Boomerang",
                Device::Controller => "Dragon",
                Device::Keyboard => "Keyboard",
                Device::ZPad => "Z-Pad",
            };
            format!("P1 · {dev}")
        }
    };
    let family = match core.settings.htpc.prompts {
        // Before any controller is connected, the keyboard user sees the most common layout.
        PromptStyle::Auto => pad.as_ref().map_or(Family::XboxOne, detect_family).id(),
        PromptStyle::Xbox => Family::XboxOne.id(),
        PromptStyle::PlayStation => Family::PlayStation5.id(),
        PromptStyle::Nintendo => Family::Switch.id(),
        PromptStyle::ZPad => "zpad",
    };
    PadState {
        status,
        battery: primary.as_ref().map(|(_, info)| info.battery).unwrap_or_default(),
        name: primary.map(|(name, _)| name).unwrap_or_default(),
        family: family.to_string(),
    }
}

/// The family of a connected pad.
///
/// **Steam Input hides the real pad** behind a virtual Xbox 360 one, which is all the system
/// reports. On a Steam Deck — Steam sets `SteamDeck=1` there — the real pad is the Deck's own
/// controls; anywhere else the virtual pad's Xbox layout is the best guess there is.
/// A battery as QML reads it: a state (`""` unknown, `wired`, `discharging`, `charging`, `full`)
/// and a level (0–100, -1 when there is none).
fn battery_parts(battery: Battery) -> (&'static str, i32) {
    match battery {
        Battery::Unknown => ("", -1),
        Battery::Wired => ("wired", -1),
        Battery::Discharging(level) => ("discharging", i32::from(level)),
        Battery::Charging(level) => ("charging", i32::from(level)),
        Battery::Full => ("full", 100),
    }
}

fn detect_family(pad: &PadInfo) -> Family {
    if Family::is_steam_virtual(pad.vendor, pad.product) {
        return match std::env::var("SteamDeck").as_deref() {
            Ok("1") => Family::SteamDeck,
            _ => Family::XboxOne,
        };
    }
    match Family::detect(pad.vendor, pad.product, &pad.os_name) {
        // The mapping's name sometimes says more than the system's.
        Family::Generic => Family::detect(pad.vendor, pad.product, &pad.name),
        family => family,
    }
}

/// The buttons that open the Quick Menu.
fn quick_buttons(combo: QuickMenuCombo) -> Vec<Button> {
    match combo {
        QuickMenuCombo::L3R3 => vec![Button::LeftStickClick, Button::RightStickClick],
        QuickMenuCombo::StartSelect => vec![Button::Start, Button::Select],
        QuickMenuCombo::Guide => vec![Button::Guide],
    }
}

/// The text prompts (`promptOk`… `promptQuick`), for places that show words instead of icons,
/// and the Quick Menu's buttons.
fn prompt_texts(family: &str, combo: QuickMenuCombo) -> ([String; 9], Vec<Button>) {
    let buttons = [
        Button::South,
        Button::East,
        Button::West,
        Button::North,
        Button::LeftShoulder,
        Button::RightShoulder,
        Button::Start,
        Button::Select,
    ];
    let quick = quick_buttons(combo);
    // The Z-Pad's numbers, as `glyphs::zpad` in `zeebx-qt-core` draws them.
    let zpad = |button: Button| match button {
        Button::South => "1",
        Button::East => "4",
        Button::West => "2",
        Button::North => "3",
        Button::LeftShoulder => "ZL",
        Button::RightShoulder => "ZR",
        Button::Start => "START",
        Button::Select => "HOME",
        other => gamepad_glyphs::label(Family::Generic, other),
    };
    let label = |button: Button| match Family::from_id(family) {
        Some(family) => gamepad_glyphs::label(family, button),
        None => zpad(button),
    };
    let mut texts: [String; 9] = Default::default();
    for (text, button) in texts.iter_mut().zip(buttons) {
        *text = label(button).to_string();
    }
    texts[8] = quick.iter().map(|&b| label(b)).collect::<Vec<_>>().join("+");
    (texts, quick)
}

#[derive(Default)]
pub struct HtpcControllerRust {
    theme_id: QString,
    theme_name: QString,
    theme_url: QString,
    theme_version: i32,
    dark_theme: bool,
    bg_color: QString,
    bg_alt_color: QString,
    surface_color: QString,
    surface_solid_color: QString,
    border_color: QString,
    text_color: QString,
    muted_color: QString,
    accent_color: QString,
    accent_text_color: QString,
    accent_soft_color: QString,
    accent_glow_color: QString,
    reel_bg_color: QString,
    warning_color: QString,
    error_color: QString,
    prompt_ok: QString,
    prompt_back: QString,
    prompt_x: QString,
    prompt_y: QString,
    prompt_l1: QString,
    prompt_r1: QString,
    prompt_start: QString,
    prompt_select: QString,
    prompt_quick: QString,
    overscan_percent: i32,
    controller_status: QString,
    controller_name: QString,
    glyph_family: QString,
    quick_buttons: QStringList,
    battery_level: i32,
    battery_state: QString,
    battery_percent_shown: bool,
    active_game_title: QString,
    active_game_cover: QString,
    slot_serial: i32,
    fallback_notice: QString,
}

impl cxx_qt::Initialize for qobject::HtpcController {
    fn initialize(self: Pin<&mut Self>) {
        self.apply_snapshot();
    }
}

impl qobject::HtpcController {
    fn apply_pad(mut self: Pin<&mut Self>, pad: &PadState) {
        let status = QString::from(&pad.status);
        if *self.controller_status() != status {
            self.as_mut().set_controller_status(status);
        }
        let name = QString::from(&pad.name);
        if *self.controller_name() != name {
            self.as_mut().set_controller_name(name);
        }
        let family = QString::from(&pad.family);
        if *self.glyph_family() != family {
            self.as_mut().set_glyph_family(family);
        }
        let (state, level) = battery_parts(pad.battery);
        let state = QString::from(state);
        if *self.battery_state() != state {
            self.as_mut().set_battery_state(state);
        }
        if *self.battery_level() != level {
            self.as_mut().set_battery_level(level);
        }
    }

    fn apply_snapshot(mut self: Pin<&mut Self>) {
        let snap = build_snapshot();
        let (g, quick) = prompt_texts(&snap.pad.family, snap.quick_combo);

        self.as_mut().set_theme_id(QString::from(&snap.theme_id));
        self.as_mut().set_theme_name(QString::from(&snap.theme_name));
        self.as_mut().set_theme_url(QString::from(&snap.theme_url));
        self.as_mut().set_dark_theme(snap.colors.dark);
        self.as_mut().set_bg_color(QString::from(&snap.colors.background));
        self.as_mut()
            .set_bg_alt_color(QString::from(&snap.colors.background_alt));
        self.as_mut()
            .set_surface_color(QString::from(&snap.colors.surface));
        self.as_mut()
            .set_surface_solid_color(QString::from(&snap.colors.surface_solid));
        self.as_mut()
            .set_border_color(QString::from(&snap.colors.border));
        self.as_mut().set_text_color(QString::from(&snap.colors.text));
        self.as_mut().set_muted_color(QString::from(&snap.colors.muted));
        self.as_mut()
            .set_accent_color(QString::from(&snap.colors.accent));
        self.as_mut()
            .set_accent_text_color(QString::from(&snap.colors.accent_text));
        self.as_mut()
            .set_accent_soft_color(QString::from(&snap.colors.accent_soft));
        self.as_mut()
            .set_accent_glow_color(QString::from(&snap.colors.accent_glow));
        self.as_mut()
            .set_reel_bg_color(QString::from(&snap.colors.reel_bg));
        self.as_mut()
            .set_warning_color(QString::from(&snap.colors.warning));
        self.as_mut().set_error_color(QString::from(&snap.colors.error));

        self.as_mut().set_prompt_ok(QString::from(&g[0]));
        self.as_mut().set_prompt_back(QString::from(&g[1]));
        self.as_mut().set_prompt_x(QString::from(&g[2]));
        self.as_mut().set_prompt_y(QString::from(&g[3]));
        self.as_mut().set_prompt_l1(QString::from(&g[4]));
        self.as_mut().set_prompt_r1(QString::from(&g[5]));
        self.as_mut().set_prompt_start(QString::from(&g[6]));
        self.as_mut().set_prompt_select(QString::from(&g[7]));
        self.as_mut().set_prompt_quick(QString::from(&g[8]));

        self.as_mut().set_overscan_percent(snap.overscan);
        let mut buttons = QStringList::default();
        for button in quick {
            buttons.append(QString::from(button.id()));
        }
        self.as_mut().set_quick_buttons(buttons);
        let shown = emu_core::with(|core| core.settings.htpc.battery_percent);
        self.as_mut().set_battery_percent_shown(shown);
        self.as_mut().apply_pad(&snap.pad);
        apply_light(&snap.colors.accent);
        let next = self.theme_version().wrapping_add(1);
        self.as_mut().set_theme_version(next);
    }

    pub fn poll_commands(
        mut self: Pin<&mut Self>,
        in_game: bool,
        quick_menu_open: bool,
    ) -> QList<i32> {
        let now = Instant::now();
        let (pressed, maybe_status) = emu_core::with(|core| {
            core.each_frame();
            core.host_input.gamepads.poll();
            let combo = core.settings.htpc.quick_menu;
            let primary = core.settings.controls.player(0).and_then(|p| p.device.clone());
            let pressed =
                htpc_input::read_gamepads(&core.host_input.gamepads, combo, primary.as_deref());

            let refresh_status = with_htpc(|rt| {
                let due = rt
                    .last_pad_check
                    .is_none_or(|t| now.saturating_duration_since(t).as_millis() >= 900);
                if due {
                    rt.last_pad_check = Some(now);
                }
                due
            });

            let status = refresh_status.then(|| pad_state(core));
            (pressed, status)
        });

        if let Some(pad) = maybe_status {
            let family_changed = *self.glyph_family() != QString::from(&pad.family);
            self.as_mut().apply_pad(&pad);
            if family_changed {
                // The labels follow the family: picking up another pad changes them all.
                self.as_mut().apply_snapshot();
            }
        }

        let quick_menu_only = in_game && !quick_menu_open;
        let cmds = with_htpc(|rt| rt.navigation.poll(pressed, quick_menu_only, now));
        let codes: Vec<i32> = cmds.into_iter().map(|c| c as i32).collect();
        QList::from(codes)
    }

    pub fn mute_navigation(&self) {
        with_htpc(|rt| rt.navigation.mute());
    }

    pub fn theme_names(&self) -> QStringList {
        let lang = emu_core::with(|core| core.catalog.current().to_string());
        with_htpc(|rt| {
            let mut list = QStringList::default();
            for theme in &rt.themes {
                list.append(QString::from(theme.name(&lang)));
            }
            list
        })
    }

    pub fn current_theme_index(&self) -> i32 {
        let id = emu_core::with(|core| core.settings.htpc.theme.clone());
        with_htpc(|rt| {
            rt.themes
                .iter()
                .position(|t| t.id == id)
                .unwrap_or(0) as i32
        })
    }

    pub fn select_theme(mut self: Pin<&mut Self>, index: i32) {
        let chosen = with_htpc(|rt| {
            usize::try_from(index)
                .ok()
                .and_then(|i| rt.themes.get(i))
                .map(|t| t.id.clone())
        });
        let Some(id) = chosen else {
            return;
        };
        emu_core::with(|core| {
            core.settings.htpc.theme = id;
            core.save_settings_file();
        });
        self.as_mut().set_fallback_notice(QString::default());
        reset_theme_sounds();
        self.apply_snapshot();
    }

    pub fn reload_themes(mut self: Pin<&mut Self>) {
        with_htpc(|rt| {
            rt.themes = htpc_themes::load(&htpc_themes::dirs());
        });
        self.as_mut().set_fallback_notice(QString::default());
        reset_theme_sounds();
        self.apply_snapshot();
    }

    pub fn themes_dir(&self) -> QString {
        let dir = zeebx::config::config_dir().join("htpc-themes");
        let _ = std::fs::create_dir_all(&dir);
        QString::from(&dir.display().to_string())
    }

    fn current_palette_options(&self) -> (String, Vec<PaletteOption>) {
        let (theme_id, zeebx_themes, lang) = emu_core::with(|core| {
            (
                core.settings.htpc.theme.clone(),
                core.themes.clone(),
                core.catalog.current().to_string(),
            )
        });
        with_htpc(|rt| {
            let theme = active_theme_from(&rt.themes, &theme_id);
            (
                theme.id.clone(),
                htpc_themes::palette_options(theme, &zeebx_themes, &lang),
            )
        })
    }

    pub fn palette_labels(&self) -> QStringList {
        let (_, opts) = self.current_palette_options();
        emu_core::with(|core| {
            let mut list = QStringList::default();
            for opt in opts {
                let text = if opt.is_catalog_key {
                    core.catalog.get(&opt.label)
                } else {
                    opt.label.as_str()
                };
                list.append(QString::from(text));
            }
            list
        })
    }

    pub fn current_palette_index(&self) -> i32 {
        let (theme_id, opts) = self.current_palette_options();
        let current = emu_core::with(|core| {
            core.settings
                .htpc
                .theme_colors
                .get(&theme_id)
                .and_then(|c| c.palette.clone())
                .unwrap_or_default()
        });
        opts.iter()
            .position(|o| o.key == current)
            .unwrap_or(0) as i32
    }

    pub fn select_palette(self: Pin<&mut Self>, index: i32) {
        let (theme_id, opts) = self.current_palette_options();
        let Some(opt) = usize::try_from(index).ok().and_then(|i| opts.get(i)) else {
            return;
        };
        emu_core::with(|core| {
            let entry = core.settings.htpc.theme_colors.entry(theme_id).or_default();
            entry.palette = (!opt.key.is_empty()).then(|| opt.key.clone());
            core.save_settings_file();
        });
        self.apply_snapshot();
    }

    pub fn accent_labels(&self) -> QStringList {
        emu_core::with(|core| {
            let mut list = QStringList::default();
            for (_, key) in ACCENT_PRESETS {
                list.append(QString::from(core.catalog.get(key)));
            }
            list
        })
    }

    pub fn current_accent_index(&self) -> i32 {
        let theme_id = emu_core::with(|core| core.settings.htpc.theme.clone());
        let resolved_id = with_htpc(|rt| active_theme_from(&rt.themes, &theme_id).id.clone());
        let current = emu_core::with(|core| {
            core.settings
                .htpc
                .theme_colors
                .get(&resolved_id)
                .and_then(|c| c.accent.clone())
                .unwrap_or_default()
        });
        ACCENT_PRESETS
            .iter()
            .position(|(hex, _)| hex.eq_ignore_ascii_case(&current))
            .unwrap_or(0) as i32
    }

    pub fn select_accent(self: Pin<&mut Self>, index: i32) {
        let Some(&(hex, _)) = usize::try_from(index).ok().and_then(|i| ACCENT_PRESETS.get(i))
        else {
            return;
        };
        let theme_id = emu_core::with(|core| core.settings.htpc.theme.clone());
        let resolved_id = with_htpc(|rt| active_theme_from(&rt.themes, &theme_id).id.clone());
        emu_core::with(|core| {
            let entry = core.settings.htpc.theme_colors.entry(resolved_id).or_default();
            entry.accent = (!hex.is_empty()).then(|| hex.to_string());
            core.save_settings_file();
        });
        self.apply_snapshot();
    }

    pub fn fallback_to_default(mut self: Pin<&mut Self>, failed_name: &QString) {
        let failed = String::from(failed_name);
        let notice = emu_core::with(|core| {
            core.settings.htpc.theme = DEFAULT_THEME_ID.to_string();
            core.save_settings_file();
            core.catalog
                .format("htpc.theme.fallback", &[("theme", &failed)])
        });
        self.as_mut().set_fallback_notice(QString::from(&notice));
        reset_theme_sounds();
        self.apply_snapshot();
    }

    pub fn prompt_labels(&self) -> QStringList {
        emu_core::with(|core| {
            let mut list = QStringList::default();
            for style in PromptStyle::ALL {
                list.append(QString::from(core.catalog.get(style.key_id())));
            }
            list
        })
    }

    pub fn current_prompt_index(&self) -> i32 {
        let current = emu_core::with(|core| core.settings.htpc.prompts);
        PromptStyle::ALL
            .iter()
            .position(|&s| s == current)
            .unwrap_or(0) as i32
    }

    pub fn select_prompt(self: Pin<&mut Self>, index: i32) {
        let Some(&style) = usize::try_from(index).ok().and_then(|i| PromptStyle::ALL.get(i))
        else {
            return;
        };
        emu_core::with(|core| {
            core.settings.htpc.prompts = style;
            core.save_settings_file();
        });
        self.apply_snapshot();
    }

    pub fn quick_combo_labels(&self) -> QStringList {
        emu_core::with(|core| {
            let mut list = QStringList::default();
            for combo in QuickMenuCombo::ALL {
                list.append(QString::from(core.catalog.get(combo.key_id())));
            }
            list
        })
    }

    pub fn current_quick_combo_index(&self) -> i32 {
        let current = emu_core::with(|core| core.settings.htpc.quick_menu);
        QuickMenuCombo::ALL
            .iter()
            .position(|&c| c == current)
            .unwrap_or(0) as i32
    }

    pub fn select_quick_combo(self: Pin<&mut Self>, index: i32) {
        let Some(&combo) = usize::try_from(index)
            .ok()
            .and_then(|i| QuickMenuCombo::ALL.get(i))
        else {
            return;
        };
        emu_core::with(|core| {
            core.settings.htpc.quick_menu = combo;
            core.save_settings_file();
        });
        self.apply_snapshot();
    }

    pub fn set_overscan(self: Pin<&mut Self>, percent: i32) {
        let clamped = percent.clamp(0, 8) as u8;
        emu_core::with(|core| {
            core.settings.htpc.overscan_percent = clamped;
            core.save_settings_file();
        });
        self.apply_snapshot();
    }

    pub fn has_roms_dir(&self) -> bool {
        emu_core::with(|core| core.settings.roms_dir.is_some())
    }

    pub fn roms_dir(&self) -> QString {
        emu_core::with(|core| {
            core.settings
                .roms_dir
                .as_ref()
                .map(|p| QString::from(&p.display().to_string()))
                .unwrap_or_default()
        })
    }

    pub fn set_roms_dir(&self, path: &QString) {
        let dir = PathBuf::from(String::from(path));
        if dir.is_dir() {
            emu_core::with(|core| core.set_roms_dir(dir));
        }
    }

    pub fn refresh_active_game(mut self: Pin<&mut Self>) {
        let (title, cover) = emu_core::with(|core| {
            (
                core.title().unwrap_or_default(),
                core.running_game_cover(),
            )
        });
        self.as_mut().set_active_game_title(QString::from(&title));
        self.as_mut().set_active_game_cover(QString::from(&cover));
    }

    pub fn set_paused(&self, paused: bool) {
        emu_core::with(|core| core.set_paused(paused));
    }

    pub fn port0_device_label(&self) -> QString {
        let label = emu_core::with(|core| match core.port0_device() {
            Device::Boomerang => core.catalog.get("controls.kind.boomerang").to_string(),
            Device::Controller => core.catalog.get("controls.kind.dragon").to_string(),
            Device::Keyboard => core.catalog.get("controls.kind.keyboard").to_string(),
            Device::ZPad => core.catalog.get("controls.kind.zpad").to_string(),
        });
        QString::from(&label)
    }

    pub fn toggle_port0_device(mut self: Pin<&mut Self>) -> QString {
        let label = emu_core::with(|core| {
            let next = match core.port0_device() {
                Device::Boomerang => Device::ZPad,
                _ => Device::Boomerang,
            };
            core.set_port0_device(next);
            match next {
                Device::Boomerang => core.catalog.get("controls.kind.boomerang").to_string(),
                _ => core.catalog.get("controls.kind.zpad").to_string(),
            }
        });
        self.as_mut().apply_snapshot();
        QString::from(&label)
    }

    pub fn port0_dpad_to_axes(&self) -> bool {
        emu_core::with(|core| {
            core.settings
                .controls
                .player(0)
                .is_some_and(|p| p.dpad_to_axes)
        })
    }

    pub fn toggle_port0_dpad_to_axes(&self) -> bool {
        emu_core::with(|core| {
            let player = core.settings.controls.player_mut(0);
            player.dpad_to_axes = !player.dpad_to_axes;
            let next = player.dpad_to_axes;
            core.save_settings_file();
            next
        })
    }

    pub fn scaling_label(&self) -> QString {
        let label = emu_core::with(|core| {
            core.catalog
                .get(core.settings.graphics.scaling.key())
                .to_string()
        });
        QString::from(&label)
    }

    pub fn cycle_scaling(&self) -> QString {
        let label = emu_core::with(|core| {
            let cur = core.settings.graphics.scaling;
            let idx = Scaling::ALL.iter().position(|&s| s == cur).unwrap_or(0);
            let next = Scaling::ALL[(idx + 1) % Scaling::ALL.len()];
            core.settings.graphics.scaling = next;
            core.save_settings_file();
            core.catalog.get(next.key()).to_string()
        });
        QString::from(&label)
    }

    pub fn bump_slot_serial(mut self: Pin<&mut Self>) {
        let next = self.slot_serial().wrapping_add(1);
        self.as_mut().set_slot_serial(next);
    }

    pub fn zwheel_available(&self) -> bool {
        emu_core::with(|core| core.z_wheel.is_some())
    }

    pub fn zwheel_asset(&self, path: &QString) -> QString {
        let path = String::from(path);
        asset_url(emu_core::with(|core| core.zwheel_asset(&path)))
    }

    pub fn zwheel_game_asset(&self, line: i32, name: &QString) -> QString {
        game_asset_url(line, name, false)
    }

    pub fn zwheel_scene_asset(&self, line: i32, name: &QString) -> QString {
        game_asset_url(line, name, true)
    }

    pub fn zwheel_scene_folder(&self, line: i32) -> QString {
        let Ok(line) = usize::try_from(line) else {
            return QString::default();
        };
        let folder = emu_core::with(|core| core.zwheel_scene_folder(line));
        QString::from(&folder.unwrap_or_default())
    }

    pub fn slot_has_thumbnail(&self, slot: i32) -> bool {
        let Ok(index) = usize::try_from(slot) else {
            return false;
        };
        emu_core::with(|core| core.slot_image(&format!("slot/0/{index}")).is_some())
    }

    pub fn sync_after_global_change(self: Pin<&mut Self>) {
        self.apply_snapshot();
    }

    pub fn snapshot_path(&self) -> QString {
        QString::from(&zeebx::config::env_var("ZEEBX_HTPC_SNAPSHOT").unwrap_or_default())
    }

    pub fn snapshot_script(&self) -> QList<i32> {
        let script = zeebx::config::env_var("ZEEBX_HTPC_SNAPSHOT_SCRIPT").unwrap_or_default();
        let codes: Vec<i32> = script
            .split(',')
            .filter_map(|code| code.trim().parse().ok())
            .collect();
        QList::from(codes)
    }

    pub fn claim_primary(mut self: Pin<&mut Self>) -> i32 {
        let claimed = emu_core::with(|core| {
            core.host_input.gamepads.poll();
            let Some(name) = core.host_input.gamepads.last_used_name() else {
                return -1;
            };
            let names = core.host_input.gamepads.names();
            let player = core.settings.controls.player(0);
            let current = player.and_then(|p| p.device.clone());
            // With no controller chosen, player 1 has the first connected one.
            let already = player.is_some_and(|p| p.enabled)
                && match &current {
                    Some(current) => *current == name,
                    None => names.first() == Some(&name),
                };
            if already {
                return 0;
            }
            release_elsewhere(core, 0, &name);
            let player = core.settings.controls.player_mut(0);
            player.enabled = true;
            player.device = Some(name);
            core.save_settings_file();
            core.ports_changed();
            1
        });
        if claimed == 1 {
            self.as_mut().apply_snapshot();
        }
        claimed
    }

    pub fn pad_names(&self) -> QStringList {
        let pads = emu_core::with(|core| core.host_input.gamepads.pads());
        let mut list = QStringList::default();
        for (name, _) in pads {
            list.append(QString::from(&name));
        }
        list
    }

    pub fn pad_kinds(&self) -> QStringList {
        let pads = emu_core::with(|core| core.host_input.gamepads.pads());
        let mut list = QStringList::default();
        for (_, info) in pads {
            list.append(QString::from(detect_family(&info).display_name()));
        }
        list
    }

    pub fn pad_glyph_families(&self) -> QStringList {
        let pads = emu_core::with(|core| core.host_input.gamepads.pads());
        let mut list = QStringList::default();
        for (_, info) in pads {
            list.append(QString::from(detect_family(&info).id()));
        }
        list
    }

    pub fn player_pad(&self, port: i32) -> i32 {
        let Ok(port) = usize::try_from(port) else {
            return -2;
        };
        emu_core::with(|core| {
            let player = core.settings.controls.player(port).filter(|p| p.enabled);
            // A port past the first with no controller of its own takes the pad at its position
            // — player 2 the second connected. That is a pad playing, not "none": -3 says so.
            if port > 0 && player.is_some_and(|p| p.device.is_none()) {
                return -3;
            }
            match player.and_then(|p| p.device.clone()) {
                None => -2,
                Some(name) => core
                    .host_input
                    .gamepads
                    .names()
                    .iter()
                    .position(|n| *n == name)
                    .map_or(-1, |i| i as i32),
            }
        })
    }

    pub fn set_player_pad(mut self: Pin<&mut Self>, port: i32, index: i32) {
        let Ok(port) = usize::try_from(port) else {
            return;
        };
        emu_core::with(|core| {
            let name = usize::try_from(index)
                .ok()
                .and_then(|i| core.host_input.gamepads.names().into_iter().nth(i));
            if let Some(name) = &name {
                release_elsewhere(core, port, name);
            }
            let player = core.settings.controls.player_mut(port);
            // Player 1 always plays: without a controller of its own it takes the first one.
            player.enabled = port == 0 || name.is_some();
            player.device = name;
            core.save_settings_file();
            core.ports_changed();
        });
        self.as_mut().apply_snapshot();
    }

    pub fn pad_batteries(&self) -> QStringList {
        let pads = emu_core::with(|core| core.host_input.gamepads.pads());
        let mut list = QStringList::default();
        for (_, info) in pads {
            let (state, level) = battery_parts(info.battery);
            list.append(QString::from(&format!("{state}:{level}")));
        }
        list
    }

    pub fn controller_light(&self) -> bool {
        emu_core::with(|core| core.settings.htpc.controller_light)
    }

    pub fn toggle_controller_light(self: Pin<&mut Self>) {
        emu_core::with(|core| {
            core.settings.htpc.controller_light = !core.settings.htpc.controller_light;
            core.save_settings_file();
        });
        let accent = self.accent_color().to_string();
        apply_light(&accent);
    }

    pub fn toggle_battery_percent(mut self: Pin<&mut Self>) {
        let shown = emu_core::with(|core| {
            core.settings.htpc.battery_percent = !core.settings.htpc.battery_percent;
            core.save_settings_file();
            core.settings.htpc.battery_percent
        });
        self.as_mut().set_battery_percent_shown(shown);
    }

    pub fn primary_pad_info(&self) -> QString {
        let text = emu_core::with(|core| {
            let pads = core.host_input.gamepads.pads();
            let wanted = core.settings.controls.player(0).and_then(|p| p.device.clone());
            let pad = match wanted {
                Some(name) => pads.into_iter().find(|(n, _)| *n == name),
                None => pads.into_iter().next(),
            };
            pad.map(|(_, info)| {
                let hex = |id: Option<u16>| id.map_or("----".to_string(), |id| format!("{id:04x}"));
                format!(
                    "{} · {}:{}",
                    detect_family(&info).display_name(),
                    hex(info.vendor),
                    hex(info.product)
                )
            })
            .unwrap_or_default()
        });
        QString::from(&text)
    }

    pub fn play_sound(&self, name: &QString) {
        let Some(cue) = Cue::from_name(&String::from(name)) else {
            return;
        };
        if emu_core::with(|core| core.settings.htpc.ui_sounds) {
            with_audio(|audio, _| audio.play(cue));
        }
    }

    pub fn set_sound(&self, name: &QString, url: &QString) -> bool {
        let Some(cue) = Cue::from_name(&String::from(name)) else {
            return false;
        };
        let path = ui_audio::local_path(&String::from(url));
        let mut done = false;
        with_audio(|audio, _| match audio.replace(cue, path.as_deref()) {
            Ok(()) => done = true,
            Err(error) => {
                zeebx::logging!(zeebx::logging::Level::Warning, "midia", "interface sound: {error}")
            }
        });
        done
    }

    pub fn reset_sounds(&self) {
        with_audio(|audio, _| audio.reset());
    }

    pub fn set_music_active(&self, active: bool) {
        with_htpc(|rt| rt.music_wanted = active);
        with_audio(|audio, play| audio.set_music(play));
    }

    pub fn ui_sounds_on(&self) -> bool {
        emu_core::with(|core| core.settings.htpc.ui_sounds)
    }

    pub fn toggle_ui_sounds(&self) {
        emu_core::with(|core| {
            core.settings.htpc.ui_sounds = !core.settings.htpc.ui_sounds;
            core.save_settings_file();
        });
    }

    pub fn ui_sound_volume(&self) -> i32 {
        emu_core::with(|core| i32::from(core.settings.htpc.ui_sound_volume))
    }

    pub fn set_ui_sound_volume(&self, percent: i32) {
        emu_core::with(|core| {
            core.settings.htpc.ui_sound_volume = percent.clamp(0, 100) as u8;
            core.save_settings_file();
        });
        with_audio(|_, _| {});
    }

    pub fn music_on(&self) -> bool {
        emu_core::with(|core| core.settings.htpc.music)
    }

    pub fn toggle_music(&self) {
        emu_core::with(|core| {
            core.settings.htpc.music = !core.settings.htpc.music;
            core.save_settings_file();
        });
        with_audio(|audio, play| audio.set_music(play));
    }

    pub fn music_volume(&self) -> i32 {
        emu_core::with(|core| i32::from(core.settings.htpc.music_volume))
    }

    pub fn set_music_volume(&self, percent: i32) {
        emu_core::with(|core| {
            core.settings.htpc.music_volume = percent.clamp(0, 100) as u8;
            core.save_settings_file();
        });
        with_audio(|_, _| {});
    }
}

// -----------------------------------------------------------------------------
// FolderBrowser: 100% gamepad-navigable directory picker (no OS mouse dialogs)
// -----------------------------------------------------------------------------

#[derive(Default)]
pub struct FolderBrowserRust {
    current_path: QString,
    entries: QStringList,
    rom_count: i32,
    has_parent: bool,
    paths: Vec<PathBuf>,
}

fn default_browse_dir() -> PathBuf {
    if let Some(roms) = emu_core::with(|core| core.settings.roms_dir.clone())
        && roms.is_dir()
    {
        return roms;
    }
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(home) = std::env::var(var) {
            let p = PathBuf::from(home);
            if p.is_dir() {
                return p;
            }
        }
    }
    PathBuf::from("/")
}

fn count_rom_candidates(dir: &Path) -> i32 {
    let Ok(read) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut count = 0;
    for entry in read.flatten() {
        let p = entry.path();
        if p.is_file()
            && let Some(ext) = p.extension().and_then(|e| e.to_str())
            && matches!(ext.to_ascii_lowercase().as_str(), "zip" | "mod" | "7z")
        {
            count += 1;
        }
    }
    count
}

impl qobject::FolderBrowser {
    fn load_dir(mut self: Pin<&mut Self>, dir: PathBuf) {
        let canonical = std::fs::canonicalize(&dir).unwrap_or(dir);
        let parent_label = emu_core::with(|core| core.catalog.get("htpc.folder.parent").to_string());

        let mut names = QStringList::default();
        let mut paths = Vec::new();
        let has_parent = canonical.parent().is_some();
        if let Some(parent) = canonical.parent() {
            names.append(QString::from(&parent_label));
            paths.push(parent.to_path_buf());
        }

        let mut children: Vec<(String, PathBuf)> = std::fs::read_dir(&canonical)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_dir() {
                    return None;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    return None;
                }
                Some((name, path))
            })
            .collect();
        children.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        for (name, path) in children {
            names.append(QString::from(&name));
            paths.push(path);
        }

        let rom_count = count_rom_candidates(&canonical);
        self.as_mut().rust_mut().paths = paths;
        self.as_mut()
            .set_current_path(QString::from(&canonical.display().to_string()));
        self.as_mut().set_entries(names);
        self.as_mut().set_rom_count(rom_count);
        self.as_mut().set_has_parent(has_parent);
    }

    pub fn open(self: Pin<&mut Self>, initial: &QString) {
        let text = String::from(initial);
        let dir = if !text.is_empty() && Path::new(&text).is_dir() {
            PathBuf::from(text)
        } else {
            default_browse_dir()
        };
        self.load_dir(dir);
    }

    pub fn enter(self: Pin<&mut Self>, index: i32) {
        let target = usize::try_from(index)
            .ok()
            .and_then(|i| self.rust().paths.get(i))
            .cloned();
        if let Some(path) = target {
            self.load_dir(path);
        }
    }

    pub fn go_up(self: Pin<&mut Self>) {
        if *self.has_parent() {
            self.enter(0);
        }
    }
}

/// The URL QML loads a Z-Wheel file from, or an empty string: QML tests the string, and an
/// `Image` with an empty source draws nothing instead of logging an error.
fn asset_url(path: Option<PathBuf>) -> QString {
    path.map(|path| QString::from(&htpc_themes::file_url(&path)))
        .unwrap_or_default()
}

fn game_asset_url(line: i32, name: &QString, scene: bool) -> QString {
    let Ok(line) = usize::try_from(line) else {
        return QString::default();
    };
    let name = String::from(name);
    asset_url(emu_core::with(|core| core.zwheel_game_asset(line, scene, &name)))
}

/// Paints the Sony pads' light bar with the theme's accent (`#rrggbb`), or hands it back when the
/// player turned that off. Called with every theme snapshot: a new theme, palette or accent
/// reaches the pad in the same beat it reaches the screen. The reader skips a color it already
/// sent.
fn apply_light(accent: &str) {
    emu_core::with(|core| {
        let color = core.settings.htpc.controller_light.then(|| rgb(accent)).flatten();
        core.host_input.gamepads.set_light(color);
    });
}

/// `#rrggbb` as three bytes.
fn rgb(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?;
    let value = u32::from_str_radix(digits.get(..6)?, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}
