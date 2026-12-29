//! The console running, with nothing around it.
//!
//! It is what the two modes — with a window and without — have in common: the session, input, the
//! clock and the Z-Wheel chain. The only thing that differs between them is where the frame goes,
//! and that is left out of here on purpose: the one with a window calls [`Console::step`] and
//! paints; the one without calls the same [`Console::step`] and writes.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use zeebx::input::gamepads::Gamepads;
use zeebx::input::{self, Pad};
use zeebx::session::{MAX_SLICE, Session, Step};
use zeebx::ui::library::{self, Game};
use zeebx::ui::settings::Settings;

use crate::config::Headless;
use crate::host_input::{self, Keyboard};

/// State files to restore at startup or write during this invocation.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StateOptions {
    pub restore: Option<PathBuf>,
    pub save: Option<PathBuf>,
    pub save_after_ms: Option<u32>,
}

const MAX_STATE_BYTES: u64 = 128 * 1024 * 1024;

fn recover_state_backup(path: &Path) {
    let backup = path.with_extension("zbxstate.bak");
    if !path.exists() && backup.is_file() {
        let _ = std::fs::rename(backup, path);
    }
}

fn read_state_file(path: &Path) -> Result<Vec<u8>, String> {
    recover_state_backup(path);
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{}: not a regular state file", path.display()));
    }
    if metadata.len() == 0 {
        return Err(format!("{}: the save state is empty", path.display()));
    }
    if metadata.len() > MAX_STATE_BYTES {
        return Err(format!(
            "{}: the save state exceeds the {} MB limit",
            path.display(),
            MAX_STATE_BYTES / (1024 * 1024)
        ));
    }
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write_state_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("the core returned an empty save state".to_string());
    }
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return Err(format!(
            "the save state exceeds the {} MB limit",
            MAX_STATE_BYTES / (1024 * 1024)
        ));
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    recover_state_backup(path);
    if path.exists() && !path.is_file() {
        return Err(format!("{}: not a regular state file", path.display()));
    }

    // Keep the last valid file until the replacement is fully written. The backup also recovers
    // automatically if the process stops between the two renames.
    let temporary = path.with_extension("zbxstate.tmp");
    let backup = path.with_extension("zbxstate.bak");
    let _ = std::fs::remove_file(&temporary);
    {
        let mut file = std::fs::File::create(&temporary)
            .map_err(|error| format!("{}: {error}", temporary.display()))?;
        file.write_all(bytes)
            .map_err(|error| format!("{}: {error}", temporary.display()))?;
        file.sync_all()
            .map_err(|error| format!("{}: {error}", temporary.display()))?;
    }
    let _ = std::fs::remove_file(&backup);
    if path.exists() {
        std::fs::rename(path, &backup).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, path);
        }
        return Err(format!("{}: {error}", path.display()));
    }
    let _ = std::fs::remove_file(backup);
    Ok(())
}

/// Why the loop ended.
pub enum LoopEnd {
    /// Keep going.
    Continue,
    /// The game stopped — finished, exited on its own or broke —, and there is nowhere to go
    /// back to.

    Finished(String),
    /// It broke in a way that needs to be reported.
    Error(String),
}

pub struct Console {
    pub settings: Settings,
    pub options: Headless,
    session: Option<Session>,
    /// What the ROMs folder holds. It is what lets the Z-Wheel open a title by ClassID.
    games: Vec<Game>,
    /// Where the console goes back to when a game exits. `None` makes the emulator exit too.
    z_wheel: Option<PathBuf>,
    /// Whether what is running was opened by the Z-Wheel. See [`Console::step`].
    via_z_wheel: bool,
    /// The GL context the session uses to rasterize 3D. With a window it is the window's; without
    /// a window, the core's offscreen one.
    gl: Option<Arc<glow::Context>>,
    pub keyboard: Keyboard,
    pads: Gamepads,
    /// The state of each port in the previous frame, to know what changed.
    prior: [Pad; input::PORTS],
    /// The BREW keys already delivered, to send only the transitions.
    delivered: HashSet<u32>,
    last: Instant,
    /// Whether the last turn found the game ahead. Whoever spins the loop uses this to sleep an
    /// instant instead of coming right back: without a window, or with vsync off, nothing else
    /// holds the turn back and the loop would burn a whole core waiting for the clock.
    ahead: bool,
    /// When to stop, in milliseconds of the game clock. `None` runs until closed.
    clock_limit: Option<u32>,
    state_options: StateOptions,
}

impl Console {
    /// Builds the console. The session does not start yet: with a window, it needs the GL context
    /// that only exists after the window opens.
    pub fn create(settings: Settings, options: Headless) -> Self {
        let games = match &options.roms {
            Some(dir) => library::scan(dir),
            None => Vec::new(),
        };
        // **Only the Z-Wheel the file points to.** The core knows how to look for one on its own
        // — in the ROMs folder and, failing that, by name inside the home folder —, and that makes
        // sense in the interface, where it is a friendly guess for someone who has not configured
        // anything yet. In a binary without an interface it does not: it would be called by another
        // program and would open something nobody asked for, found by rummaging through the home
        // of whoever ran it. The `z_wheel_in` that remains here is not a search, it is resolution —
        // it turns the `.zip`, the `.mod` or the folder the person pointed to into the path that
        // gets opened.
        let z_wheel = options.z_wheel.as_deref().and_then(library::z_wheel_in);
        Self {
            clock_limit: options.seconds.map(|s| s.saturating_mul(1000)),
            settings,
            options,
            session: None,
            games,
            z_wheel,
            via_z_wheel: false,
            gl: None,
            keyboard: Keyboard::default(),
            pads: Gamepads::new(),
            prior: Default::default(),
            delivered: HashSet::new(),
            last: Instant::now(),
            ahead: false,
            state_options: StateOptions::default(),
        }
    }

    pub fn set_state_options(&mut self, options: StateOptions) {
        self.state_options = options;
    }

    /// Whether the game is ahead of the wall clock.
    pub fn ahead(&self) -> bool {
        self.ahead
    }

    /// The context in which 3D will be rasterized. Set before opening the game.
    pub fn use_context(&mut self, gl: Option<Arc<glow::Context>>) {
        self.gl = gl;
    }

    pub fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()
    }

    /// Saves once the requested game time is reached, or on any graceful exit.
    pub fn save_state_if_due(&mut self, on_exit: bool) -> Result<bool, String> {
        let Some(path) = self.state_options.save.clone() else {
            return Ok(false);
        };
        let after_ms = self.state_options.save_after_ms;
        let (captured_ms, bytes_written) = {
            let Some(session) = self.session.as_mut() else {
                return Ok(false);
            };
            if !on_exit && after_ms.is_none_or(|limit| session.clock_ms() < limit) {
                return Ok(false);
            }
            session.can_save()?;
            session.resume_context();
            session.materialize_gl_frame();
            let captured_ms = session.clock_ms();
            let bytes = session.save_state();
            write_state_file(&path, &bytes)?;
            (captured_ms, bytes.len())
        };
        self.state_options.save = None;
        self.state_options.save_after_ms = None;
        eprintln!(
            "state: saved {bytes_written} bytes at game clock {captured_ms} ms to {}",
            path.display()
        );
        Ok(true)
    }

    /// Opens a game. One that was already running is dropped — it is what the console does.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        // The screen the Z-Wheel left keeps counting until the game draws its first one: on the
        // console the switch does not go through a black frame.
        // The pending frame of the previous session goes in before it is dropped: without this, a
        // game opened right after the Z-Wheel draws would inherit the screen from two frames back.
        if let Some(previous) = self.session.as_mut() {
            previous.materialize_gl_frame();
        }
        let previous_screen = self
            .session
            .as_ref()
            .filter(|previous| previous.class_id() == zeebx::session::Z_WHEEL)
            .map(|previous| previous.screen().to_rgb565_bytes());

        let ports = std::array::from_fn(|port| {
            self.settings
                .controls
                .player(port)
                .filter(|player| player.enabled)
                .map(|player| player.device_kind)
        });
        zeebx::audio::soundfont::set_soundfont(self.settings.audio.soundfont.clone());
        zeebx::audio::soundfont::set_effects(self.settings.audio.midi_effects);
        let g = &self.settings.graphics;
        // Removable drives from `config.ini` sit at the top of `fs:/` (`fs:/card0/...`).
        let mut storage = zeebx::storage::StoragePaths::from_root(zeebx::config::config_dir());
        storage.drives = self.settings.drive_mounts();
        let mut session = Session::start_with_storage(
            path,
            ports,
            None,
            g.gpu_rasterizer,
            self.gl.clone(),
            self.settings.z_wheel,
            &storage,
        )
        .map_err(|error| error.to_string())?;

        session.set_internal_resolution(g.internal_resolution as usize);
        session.set_aspect_ratio(g.ratio.aspect(16.0 / 9.0));
        session.set_enhancements(g.antialias as usize, g.anisotropic as usize);
        session.set_fog_allowed(g.fog);
        if let Some(screen) = previous_screen.filter(|_| session.class_id() != zeebx::session::Z_WHEEL) {
            session.inherit_screen(&screen);
        }
        // What the Z-Wheel sees as installed. Without this its list comes up empty and there is
        // nothing to open.
        session.set_installed_applets(
            self.games
                .iter()
                .filter_map(|game| Some((game.clsid?, library::module_id(&game.path)?))),
        );
        // Turning sound on here is safe **because the game has not started yet**: `start` only
        // prepares, and `EVT_APP_START` goes out on the first turn of the loop.
        let audio = &self.settings.audio;
        if let Some(error) = session.set_audio(audio.enabled, audio.volume) {
            eprintln!("warning: no sound: {error}");
        }

        eprintln!("running: {}", session.title());
        self.session = Some(session);
        if let Some(state_path) = self.state_options.restore.take() {
            let bytes = read_state_file(&state_path)?;
            let session = self.session.as_mut().expect("session was just opened");
            session.resume_context();
            session
                .restore_state(&bytes)
                .map_err(|error| format!("{}: {error}", state_path.display()))?;
            eprintln!(
                "state: restored {} at game clock {} ms",
                state_path.display(),
                session.clock_ms()
            );
        }
        self.prior = Default::default();
        self.delivered.clear();
        self.keyboard.release_all();
        self.last = Instant::now();
        Ok(())
    }

    /// Drops the session.
    ///
    /// It has to happen **before** the GL context dies: the rasterizer keeps textures and buffers
    /// created in it, and releasing them afterwards would be talking about objects that no longer
    /// exist.
    pub fn close(&mut self) {
        self.session = None;
    }

    /// One turn: reads input, moves the game forward, and handles what it asked for on exit.
    pub fn step(&mut self) -> LoopEnd {
        if self.session.is_none() {
            return LoopEnd::Finished("no game".to_string());
        }

        self.pads.poll();
        // The state of each enabled port, from its mapping. Built before borrowing the session:
        // it needs the settings, which live in the same `self`.
        let ports: Vec<(usize, Pad)> = self
            .settings
            .controls
            .enabled_players()
            .map(|(index, player)| {
                (
                    index,
                    host_input::port_pad(player, &self.keyboard, &self.pads, index),
                )
            })
            .collect();

        // The console sends BREW keys besides the controller state: it is with them that the
        // Z-Wheel navigates. Only transitions go, otherwise every loop turn would repeat the press.
        let mut current: HashSet<u32> = self
            .keyboard
            .pressed()
            .iter()
            .filter_map(|key| input::avk_for(*key))
            .collect();
        for (_, pad) in &ports {
            current.extend(
                input::controller_key_events(&Pad::default(), pad)
                    .into_iter()
                    .filter_map(|(avk, pressed)| pressed.then_some(avk)),
            );
        }
        let key_events = transitions(&mut self.delivered, current);
        for (index, pad) in &ports {
            self.prior[*index] = *pad;
        }

        let pace = self.settings.speed.pace();
        let session = self.session.as_mut().expect("checked above");
        for (index, pad) in ports {
            session.set_port_pad(index, pad);
        }
        for (avk, pressed) in key_events {
            session.set_key(avk, pressed);
        }

        // The budget is the real time that has passed since the previous turn, clamped to the
        // ceiling: it is how much the game needs to emulate to keep up with the wall clock.
        let now_instant = Instant::now();
        let slice = (now_instant - self.last).min(MAX_SLICE);
        self.last = now_instant;
        // An intermediate screen that is waiting goes to the display first, and the game does not
        // move on this turn.
        self.ahead = false;
        if !session.show_intermediate_frame() {
            // With a window, it painted in the same context since the previous turn, and the GPU
            // state mirror does not know: without telling it, the game would draw with the
            // viewport, scissor and blending it left. Without a window the context is our own and
            // this does nothing. See `Session::resume_context`.
            session.resume_context();
            match session.advance(slice, &pace) {
                Step::Stopped => return LoopEnd::Finished(session.stopped_reason().unwrap_or_default()),
                Step::Ahead => self.ahead = true,
                Step::Presented | Step::Running => {}
            }
        }

        if let Some(cap) = self.clock_limit {
            if session.clock_ms() >= cap {
                return LoopEnd::Finished("the requested time is up".to_string());
            }
        }

        // The Z-Wheel opens a game by exiting and asking for its class. It is the console that
        // makes the switch.
        if let Some(class_id) = session.take_launch_request() {
            let path = self
                .games
                .iter()
                .find(|game| game.clsid == Some(class_id))
                .map(|game| game.path.clone());
            return match path {
                Some(path) => match self.open(&path) {
                    Ok(()) => {
                        self.via_z_wheel = true;
                        LoopEnd::Continue
                    }
                    Err(error) => LoopEnd::Error(format!("{}: {error}", path.display())),
                },
                None => LoopEnd::Error(format!(
                    "the Z-Wheel asked for class {class_id:#010x}, which is not in the ROMs folder"
                )),
            };
        }

        if session.exited_on_its_own() {
            // A game that exits — through its menu, through `ISHELL_CloseApplet` — returns the
            // console to the home screen, and the Zeebo's home screen is the Z-Wheel. Without it,
            // or with `exit_with_game`, the emulator exits too: it is what an outside frontend
            // expects, since its own screen is what shows up again.
            let tick = session.class_id() == zeebx::session::Z_WHEEL || self.via_z_wheel;
            let z_wheel = self.z_wheel.clone();
            if let (false, true, Some(path)) = (self.options.exit_with_game, tick, z_wheel) {
                self.via_z_wheel = false;
                return match self.open(&path) {
                    Ok(()) => LoopEnd::Continue,
                    Err(error) => LoopEnd::Error(format!("{}: {error}", path.display())),
                };
            }
            return LoopEnd::Finished("the game exited".to_string());
        }

        LoopEnd::Continue
    }
}

/// What changed between two sets of keys: the ones released and the ones pressed.
fn transitions(prior: &mut HashSet<u32>, current: HashSet<u32>) -> Vec<(u32, bool)> {
    let mut events: Vec<_> = prior
        .difference(&current)
        .map(|&avk| (avk, false))
        .collect();
    events.extend(current.difference(prior).map(|&avk| (avk, true)));
    events.sort_unstable();
    *prior = current;
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the edges go: a key that stays pressed is not repeated, and one that was released goes
    /// out with `false`. Without this the Z-Wheel would move one step per loop turn.

    #[test]
    fn only_transitions_are_delivered() {
        let mut delivered = HashSet::new();
        assert_eq!(
            transitions(&mut delivered, HashSet::from([input::avk::UP])),
            vec![(input::avk::UP, true)]
        );
        assert!(transitions(&mut delivered, HashSet::from([input::avk::UP])).is_empty());
        assert_eq!(
            transitions(&mut delivered, HashSet::new()),
            vec![(input::avk::UP, false)]
        );
    }

    fn state_test_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("zeebx-headless-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn state_file_replacement_keeps_a_valid_file_and_recovers_backups() {
        let directory = state_test_dir("state-io");
        let path = directory.join("slot.zbxstate");
        write_state_file(&path, b"first state").unwrap();
        write_state_file(&path, b"replacement state").unwrap();
        assert_eq!(read_state_file(&path).unwrap(), b"replacement state");

        let backup = path.with_extension("zbxstate.bak");
        std::fs::rename(&path, &backup).unwrap();
        assert_eq!(read_state_file(&path).unwrap(), b"replacement state");
        assert!(path.is_file());
        assert!(!backup.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn state_writer_does_not_replace_directories() {
        let directory = state_test_dir("state-directory");
        let destination = directory.join("existing-directory");
        std::fs::create_dir_all(&destination).unwrap();
        assert!(write_state_file(&destination, b"state")
            .unwrap_err()
            .contains("not a regular state file"));
        assert!(destination.is_dir());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn state_reader_rejects_empty_and_oversized_files_before_reading() {
        let directory = state_test_dir("state-limits");
        let empty = directory.join("empty.zbxstate");
        std::fs::write(&empty, b"").unwrap();
        assert!(read_state_file(&empty).unwrap_err().contains("empty"));

        let large = directory.join("large.zbxstate");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(MAX_STATE_BYTES + 1)
            .unwrap();
        assert!(read_state_file(&large).unwrap_err().contains("128 MB"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
