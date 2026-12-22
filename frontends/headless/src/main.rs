//! Zeebx without an interface: the emulator on the command line, configured by a `config.ini`.
//!
//! It exists for whoever already has a frontend. A program that simulates the console's shell, a
//! game shelf, an arcade cabinet — none of them wants the Zeebx library on top of the screen it
//! drew itself. This binary opens the game it is given, obeys the configuration file and shows
//! nothing else.
//!
//! **The core is the same.** Graphics, audio and controller mapping are the fields the desktop
//! interface writes to `settings.json`; here they arrive through INI, which is what gets edited
//! by hand. See [`config`].

mod config;
mod console;
mod dump;
mod host_input;
mod ini;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;

use crate::config::Video;
use crate::console::{Console, LoopEnd, StateOptions};

const HELP: &str = "\
Zeebx headless — the Zeebo emulator on the command line.

  zeebx-headless [OPTIONS] GAME

GAME is required: a `.mod`, or the `.zip` that holds it. To boot into the
Z-Wheel, pass the Z-Wheel — it is a game like any other.

Options:
  --config=PATH         the configuration file to use. Without it, looks for a
                        `config.ini` next to the executable and then in the
                        system configuration directory.
  --soundfont=PATH      the `.sf2` bank MIDI music plays with, overriding
                        `[audio] soundfont`.
  --state=PATH          restore a `.zbxstate` after opening the game.
  --save-state=PATH     save a `.zbxstate` when the emulation session ends.
  --save-state-ms=MS    save once the virtual clock reaches or passes MS and
                        stop (requires `--save-state=PATH`).
  --controllers         list the controllers the system can see, with the
                        names `[port1] controller` expects.
  --example             write a commented `config.ini` to standard output.
  --help                this.
  --version             the version.

Everything else — video, audio, controls — lives in the `config.ini`.
";

fn option_value<'a>(args: &'a [String], prefix: &str) -> Result<Option<&'a str>, String> {
    let mut values = args
        .iter()
        .filter_map(|argument| argument.strip_prefix(prefix));
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(format!(
            "{} may only be given once",
            prefix.trim_end_matches('=')
        ));
    }
    if value.is_empty() {
        return Err(format!("{} needs a value", prefix.trim_end_matches('=')));
    }
    Ok(Some(value))
}

fn parse_state_options(args: &[String]) -> Result<StateOptions, String> {
    let restore = option_value(args, "--state=")?.map(PathBuf::from);
    let save = option_value(args, "--save-state=")?.map(PathBuf::from);
    let save_after_ms = option_value(args, "--save-state-ms=")?
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|_| "--save-state-ms must be a non-negative integer".to_string())
        })
        .transpose()?;
    if save_after_ms.is_some() && save.is_none() {
        return Err("--save-state-ms requires --save-state=PATH".to_string());
    }
    Ok(StateOptions {
        restore,
        save,
        save_after_ms,
    })
}

fn main() -> ExitCode {
    // **`ZEEBX_LOG` counts as the starting point, and the file wins over it.** The `config.ini` is
    // the explicit choice of whoever edited it; the variable is what serves someone debugging a
    // run without touching any file. Read before the file so the order is that one.
    zeebx::logging::from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--version") {
        println!("zeebx-headless {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--example") {
        print!("{}", config::model());
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--controllers") {
        return list_controllers();
    }

    let file = args
        .iter()
        .find_map(|a| a.strip_prefix("--config="))
        .map(PathBuf::from);
    let soundfont = args
        .iter()
        .find_map(|a| a.strip_prefix("--soundfont="))
        .map(PathBuf::from);
    let state_options = match parse_state_options(&args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    // Whatever does not start with `--` is the game. Only one: opening two means nothing.
    let game = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);
    if let Some(unknown) = args.iter().find(|a| {
        a.starts_with("--")
            && !a.starts_with("--config=")
            && !a.starts_with("--soundfont=")
            && !a.starts_with("--state=")
            && !a.starts_with("--save-state=")
            && !a.starts_with("--save-state-ms=")
    }) {
        eprintln!("error: unknown option `{unknown}`. `--help` lists what exists.");
        return ExitCode::FAILURE;
    }

    let mut loaded = config::load(file.as_deref());
    for warning in &loaded.warnings {
        eprintln!("config: {warning}");
    }
    // The command line wins over the file: it is the caller's choice, right now.
    if soundfont.is_some() {
        loaded.settings.audio.soundfont = soundfont;
    }
    let origin = loaded.origin;
    let mode = loaded.headless.video;
    let mut console = Console::create(loaded.settings, loaded.headless);
    console.set_state_options(state_options);

    // First run: leave a factory `config.ini` written, commented line by line, instead of just
    // running with the defaults and not saying where anything is changed.
    if let config::ConfigOrigin::Missing(location) = &origin {
        match config::create(location) {
            Ok(()) => eprintln!("config: none found; wrote one at {}", location.display()),
            Err(error) => eprintln!("config: no file, using factory settings ({error})"),
        }
    }

    // **The game is required, and has no default.** This binary is called by another program,
    // which knows what it wants to open; guessing something when it says nothing would be opening
    // what nobody asked for. Whoever wants the Z-Wheel passes it like any other game.
    let Some(path) = game else {
        eprintln!(
            "error: nothing to run.\n\
             \n\
             Pass the `.mod`, or the `.zip` that holds it:\n\
             \x20   zeebx-headless PATH/TO/GAME.zip"
        );
        return ExitCode::FAILURE;
    };

    match mode {
        Video::Off => windowless(console, &path),
        _ => window::run(console, path),
    }
}

/// The no-video mode: nothing on screen, and the frame goes out through `[dump]`.
fn windowless(mut console: Console, game_path: &std::path::Path) -> ExitCode {
    // Without a window there is no GL context coming from one, but 3D on the GPU is still
    // possible: the core can open an offscreen context, which is what `zeebx run` already uses to
    // measure.
    let context = match console.settings.graphics.gpu_rasterizer {
        true => match zeebx::video::context::GlContext::create() {
            Ok(context) => Some(context),
            Err(error) => {
                eprintln!("warning: no reachable GPU, 3D stays in software: {error}");
                None
            }
        },
        false => None,
    };
    console.use_context(context.as_ref().map(|c| c.gl.clone()));

    let mut output = match dump::Output::open(&console.options.dump.clone()) {
        Ok(output) => output,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = console.open(game_path) {
        eprintln!("error: {}: {error}", game_path.display());
        return ExitCode::FAILURE;
    }
    match console.save_state_if_due(false) {
        Ok(true) => return ExitCode::SUCCESS,
        Ok(false) => {}
        Err(error) => {
            eprintln!("error: could not save state: {error}");
            return ExitCode::FAILURE;
        }
    }

    // The frame is only written when it changes: the emulator loop spins many more times than the
    // game draws, and repeating the same frame would fill the pipe with identical copies.
    let mut seen = None;
    loop {
        // The core's log goes out here, once per turn. With the ring empty — the common case, at
        // the default level — this is a lock and a read.
        zeebx::logging::dump_to_stderr();
        match console.step() {
            LoopEnd::Continue => {}
            LoopEnd::Finished(reason) => {
                if let Err(error) = console.save_state_if_due(true) {
                    eprintln!("error: could not save state: {error}");
                    return ExitCode::FAILURE;
                }
                eprintln!("stopped: {reason}");
                return ExitCode::SUCCESS;
            }
            LoopEnd::Error(error) => {
                eprintln!("error: {error}");
                return ExitCode::FAILURE;
            }
        }
        match console.save_state_if_due(false) {
            Ok(true) => return ExitCode::SUCCESS,
            Ok(false) => {}
            Err(error) => {
                eprintln!("error: could not save state: {error}");
                return ExitCode::FAILURE;
            }
        }
        if console.ahead() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let large = console.options.dump.format;
        let Some(session) = console.session_mut() else {
            return ExitCode::SUCCESS;
        };
        // **The GPU frame has to be brought back before leaving here.** With deferred readback
        // (`Session::materialize_gl_frame`), the CPU screen only receives the frame when someone
        // asks for it — and this loop is exactly who asks: it compares the screen with itself so
        // as not to repeat a frame, and writes the bytes to the pipe.
        session.materialize_gl_frame();
        let now = {
            let screen = session.screen();
            (screen.generation(), screen.writes())
        };
        if seen == Some(now) {
            continue;
        }
        seen = Some(now);
        // **The raw formats always go out at the console's frame size, and only `.png` follows
        // the internal resolution.** A headerless byte stream has to keep the frame the same size
        // from start to end: 3D on the GPU comes out large and the 2D menu comes out small, and
        // whoever counts bytes on the other side would lose step at the first switch. `.png`
        // states its own size in every file, so there the larger image gets in no one's way.
        let frame = match large == config::Format::Png {
            true => session.large_frame(),
            false => None,
        };
        let frame = frame.as_ref().unwrap_or_else(|| session.screen());
        if let Err(error) = output.write(frame) {
            // The other end closed the pipe. The caller's frontend has exited, so finish any
            // requested state capture before this process returns.
            eprintln!("stopped: {error} ({} frames)", output.counted());
            return match console.save_state_if_due(true) {
                Ok(_) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("error: could not save state: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        if output.full() {
            eprintln!("stopped: wrote the {} frames requested", output.counted());
            return match console.save_state_if_due(true) {
                Ok(_) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("error: could not save state: {error}");
                    ExitCode::FAILURE
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn parses_restore_and_save_paths() {
        let options = parse_state_options(&args(&[
            "--state=resume.zbxstate",
            "--save-state=checkpoint.zbxstate",
            "--save-state-ms=45000",
        ]))
        .unwrap();
        assert_eq!(options.restore, Some(PathBuf::from("resume.zbxstate")));
        assert_eq!(options.save, Some(PathBuf::from("checkpoint.zbxstate")));
        assert_eq!(options.save_after_ms, Some(45_000));
    }

    #[test]
    fn save_on_exit_needs_no_clock_limit() {
        let options = parse_state_options(&args(&["--save-state=final.zbxstate"])).unwrap();
        assert_eq!(options.save, Some(PathBuf::from("final.zbxstate")));
        assert_eq!(options.save_after_ms, None);
    }

    #[test]
    fn rejects_clock_limit_without_save_path() {
        let error = parse_state_options(&args(&["--save-state-ms=1000"])).unwrap_err();
        assert_eq!(error, "--save-state-ms requires --save-state=PATH");
    }

    #[test]
    fn rejects_invalid_or_duplicate_state_options() {
        assert!(parse_state_options(&args(&["--save-state-ms=soon"])).is_err());
        assert!(parse_state_options(&args(&["--state=one", "--state=two"])).is_err());
        assert!(parse_state_options(&args(&["--state="])).is_err());
    }
}

/// The controllers the system sees, by the names `config.ini` expects.
fn list_controllers() -> ExitCode {
    let pads = zeebx::input::gamepads::Gamepads::new();
    let names = pads.names();
    if names.is_empty() {
        println!("no controllers visible to the system");
        return ExitCode::SUCCESS;
    }
    println!("controllers seen, in system order:");
    for (i, name) in names.iter().enumerate() {
        println!("  {i}: {name}");
    }
    println!("\nin [port1] of config.ini, for example:\n  controller = \"{}\"", names[0]);
    ExitCode::SUCCESS
}
