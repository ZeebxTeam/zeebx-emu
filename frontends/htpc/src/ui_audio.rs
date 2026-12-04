//! The HTPC interface's sounds: short cues for moving, confirming, going back, and the
//! background music of the library.
//!
//! **An output stream of its own**, not the emulator's: the library plays sounds with no game
//! open, and the emulator's stream only exists while one runs. Two streams on one device is what
//! every desktop mixer (WASAPI shared mode, PulseAudio/PipeWire, CoreAudio) is made for.
//!
//! The cues are Kenney's "Interface Sounds" (CC0, `assets/sounds/License.txt`), decoded when the
//! stream opens; the pop of the panels is synthesized, a few short tones. A theme may replace any
//! cue with a file of its own (WAV, OGG or MP3).
//!
//! The music is **streamed**: the track is about four minutes, which decoded at once would be
//! some 85 MB of `f32`. A thread decodes it a second ahead into the mixer's queue and loops it.

use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// The background music: "Lofi hip hop beat", royalty-free and free to use.
const MUSIC: &[u8] = include_bytes!("../assets/music/lofi-hip-hop-beat.mp3");

/// Kenney's files come normalized to a peak of 0.9; the synthesized cues peak near 0.2. This
/// brings the files to about the same loudness, before the volume setting.
const FILE_GAIN: f32 = 0.35;

/// The file each cue plays, from Kenney's "Interface Sounds" (CC0). Chosen by name and length:
/// the ones that repeat while a direction is held (`move`, `navigate`) are under a tenth of a
/// second, so a held stick never piles them up. `None`: synthesized.
fn builtin(cue: Cue) -> Option<&'static [u8]> {
    Some(match cue {
        Cue::Move => include_bytes!("../assets/sounds/tick_001.ogg"),
        Cue::Navigate => include_bytes!("../assets/sounds/select_007.ogg"),
        Cue::Tab => include_bytes!("../assets/sounds/glass_002.ogg"),
        Cue::Confirm => include_bytes!("../assets/sounds/confirmation_001.ogg"),
        Cue::Back => include_bytes!("../assets/sounds/back_002.ogg"),
        Cue::Launch => include_bytes!("../assets/sounds/maximize_006.ogg"),
        Cue::Open => include_bytes!("../assets/sounds/open_001.ogg"),
        Cue::Toggle => include_bytes!("../assets/sounds/toggle_002.ogg"),
        Cue::Error => include_bytes!("../assets/sounds/error_008.ogg"),
        Cue::Pop => return None,
    })
}

/// A sound file — WAV, or OGG/MP3 through the decoder the games' music uses — as stereo at
/// `rate`, scaled by `gain`.
fn decode_file(bytes: &[u8], rate: u32, gain: f32) -> Result<Vec<f32>, String> {
    let sound = match zeebx::audio::wav::parse(bytes) {
        Ok(sound) => sound,
        Err(_) => zeebx::audio::mp3::decode_detailed(bytes)?,
    };
    let mut data = sound_to_stereo(&sound, rate);
    for sample in &mut data {
        *sample *= gain;
    }
    Ok(data)
}

/// A cue's built-in sound: its file, or the synthesized one when it has none (or the file does
/// not decode, which the tests rule out).
fn built_in_sound(cue: Cue, rate: u32) -> Arc<[f32]> {
    builtin(cue)
        .and_then(|bytes| decode_file(bytes, rate, FILE_GAIN).ok())
        .unwrap_or_else(|| stereo(&synthesize(cue, rate)))
        .into()
}

/// How long the music takes to fade in or out.
const MUSIC_FADE_SECONDS: f32 = 0.8;

/// A moment the interface gives sound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// One step through the games.
    Move,
    /// One step through a menu or a list of options.
    Navigate,
    /// Changing tab or category.
    Tab,
    /// Confirming a choice.
    Confirm,
    /// Going back or closing.
    Back,
    /// Starting a game.
    Launch,
    /// Opening a menu or a panel.
    Open,
    /// Changing an option's value.
    Toggle,
    /// Something that cannot be done.
    Error,
    /// A small panel popping up — the controller panel.
    Pop,
}

impl Cue {
    const ALL: [Cue; 10] = [
        Cue::Move,
        Cue::Navigate,
        Cue::Tab,
        Cue::Confirm,
        Cue::Back,
        Cue::Launch,
        Cue::Open,
        Cue::Toggle,
        Cue::Error,
        Cue::Pop,
    ];

    /// The name QML uses: `"move"`, `"confirm"`…
    pub fn from_name(name: &str) -> Option<Cue> {
        Some(match name {
            "move" => Cue::Move,
            "navigate" => Cue::Navigate,
            "tab" => Cue::Tab,
            "confirm" => Cue::Confirm,
            "back" => Cue::Back,
            "launch" => Cue::Launch,
            "open" => Cue::Open,
            "toggle" => Cue::Toggle,
            "error" => Cue::Error,
            "pop" => Cue::Pop,
            _ => return None,
        })
    }

    fn index(self) -> usize {
        Cue::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }
}

/// A cue playing.
struct Voice {
    cue: usize,
    /// Stereo, interleaved, at the device's rate.
    data: Arc<[f32]>,
    position: usize,
}

struct Mixer {
    /// The cues as they play: the built-in ones, or a theme's file.
    cues: Vec<Arc<[f32]>>,
    /// The built-in ones, to go back to when a theme's file is dropped.
    synthesized: Vec<Arc<[f32]>>,
    voices: Vec<Voice>,
    effects_gain: f32,
    music_volume: f32,
    /// Where the music's fade is, and where it is going (0 or 1).
    music_fade: f32,
    music_target: f32,
    /// Decoded music ahead of the output, stereo interleaved.
    music: VecDeque<f32>,
}

impl Mixer {
    /// Fills `out` (stereo, interleaved).
    fn render(&mut self, out: &mut [f32], rate: u32) {
        out.fill(0.0);
        let fade_step = 1.0 / (MUSIC_FADE_SECONDS * rate as f32);
        for frame in out.chunks_exact_mut(2) {
            if self.music_fade != self.music_target {
                self.music_fade = if self.music_fade < self.music_target {
                    (self.music_fade + fade_step).min(self.music_target)
                } else {
                    (self.music_fade - fade_step).max(self.music_target)
                };
            }
            // Faded out, the music stays where it is: it resumes from there.
            if self.music_fade > 0.0
                && let (Some(l), Some(r)) = (self.music.pop_front(), self.music.pop_front())
            {
                let gain = self.music_volume * self.music_fade;
                frame[0] += l * gain;
                frame[1] += r * gain;
            }
        }
        let gain = self.effects_gain;
        self.voices.retain_mut(|voice| {
            let rest = &voice.data[voice.position..];
            let n = rest.len().min(out.len());
            for (o, s) in out[..n].iter_mut().zip(rest) {
                *o += s * gain;
            }
            voice.position += n;
            voice.position < voice.data.len()
        });
        // A soft ceiling: several cues and the music at once never clip harshly.
        for sample in out.iter_mut() {
            if sample.abs() > 0.8 {
                *sample = sample.signum() * (0.8 + 0.2 * ((sample.abs() - 0.8) / 0.2).tanh());
            }
        }
    }
}

/// The interface's sound output. Dropping it stops the music thread.
pub struct UiAudio {
    mixer: Arc<Mutex<Mixer>>,
    rate: u32,
    stop: Arc<AtomicBool>,
    music_started: bool,
    _stream: cpal::Stream,
}

impl UiAudio {
    /// Opens the default output device. `None` without one: the interface works silently.
    pub fn open() -> Option<UiAudio> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let rate = config.sample_rate.0;
        let channels = config.channels as usize;
        let synthesized: Vec<Arc<[f32]>> =
            Cue::ALL.iter().map(|&cue| built_in_sound(cue, rate)).collect();
        let mixer = Arc::new(Mutex::new(Mixer {
            cues: synthesized.clone(),
            synthesized,
            voices: Vec::new(),
            effects_gain: 0.0,
            music_volume: 0.0,
            music_fade: 0.0,
            music_target: 0.0,
            music: VecDeque::new(),
        }));

        let error = |error| {
            zeebx::logging!(zeebx::logging::Level::Warning, "midia", "interface sound: {error}");
        };
        let shared = mixer.clone();
        let mut scratch = Vec::new();
        // Mixes into a stereo buffer, then spreads it over however many channels the device has.
        let mut fill = move |frames: usize, write: &mut dyn FnMut(usize, f32)| {
            scratch.resize(frames * 2, 0.0);
            match shared.lock() {
                Ok(mut mixer) => mixer.render(&mut scratch, rate),
                Err(_) => scratch.fill(0.0),
            }
            for frame in 0..frames {
                let (l, r) = (scratch[frame * 2], scratch[frame * 2 + 1]);
                for channel in 0..channels {
                    let value = match (channels, channel) {
                        (1, _) => (l + r) * 0.5,
                        (_, 0) => l,
                        (_, 1) => r,
                        // Center, LFE and surrounds stay silent: front left and right are enough.
                        _ => 0.0,
                    };
                    write(frame * channels + channel, value);
                }
            }
        };
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| fill(data.len() / channels, &mut |i, v| data[i] = v),
                error,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    fill(data.len() / channels, &mut |i, v| data[i] = (v.clamp(-1.0, 1.0) * 32767.0) as i16)
                },
                error,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    fill(data.len() / channels, &mut |i, v| {
                        data[i] = ((v.clamp(-1.0, 1.0) * 32767.0) as i32 + 32768) as u16
                    })
                },
                error,
                None,
            ),
            other => {
                zeebx::logging!(
                    zeebx::logging::Level::Warning,
                    "midia",
                    "interface sound: unsupported sample format {other:?}"
                );
                return None;
            }
        }
        .ok()?;
        stream.play().ok()?;
        Some(UiAudio {
            mixer,
            rate,
            stop: Arc::new(AtomicBool::new(false)),
            music_started: false,
            _stream: stream,
        })
    }

    /// Plays `cue`. The same cue again cuts the previous one short: holding a direction through
    /// the games gives one tick per step, not a pile of them.
    pub fn play(&self, cue: Cue) {
        let Ok(mut mixer) = self.mixer.lock() else {
            return;
        };
        let index = cue.index();
        mixer.voices.retain(|voice| voice.cue != index);
        let data = mixer.cues[index].clone();
        mixer.voices.push(Voice { cue: index, data, position: 0 });
    }

    /// Replaces `cue` with the sound in `file` (WAV, OGG or MP3), as loud as the file is;
    /// `None` goes back to the built-in one.
    pub fn replace(&self, cue: Cue, file: Option<&Path>) -> Result<(), String> {
        let data = match file {
            Some(path) => {
                let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
                Some(decode_file(&bytes, self.rate, 1.0).map_err(|e| format!("{}: {e}", path.display()))?)
            }
            None => None,
        };
        let mut mixer = self.mixer.lock().map_err(|_| "mixer poisoned".to_string())?;
        let index = cue.index();
        mixer.cues[index] = match data {
            Some(data) => Arc::from(data),
            None => mixer.synthesized[index].clone(),
        };
        Ok(())
    }

    /// Every cue back to the synthesized one.
    pub fn reset(&self) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.cues = mixer.synthesized.clone();
        }
    }

    /// The effects' and the music's volumes, 0..=1 each, already perceptual.
    pub fn set_volumes(&self, effects: f32, music: f32) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.effects_gain = effects;
            mixer.music_volume = music;
        }
    }

    /// Fades the music in or out. The decoding thread starts the first time it is asked for.
    pub fn set_music(&mut self, playing: bool) {
        if playing && !self.music_started {
            self.music_started = true;
            let (mixer, stop, rate) = (self.mixer.clone(), self.stop.clone(), self.rate);
            let spawned = std::thread::Builder::new()
                .name("htpc-music".into())
                .spawn(move || music_thread(mixer, stop, rate));
            if let Err(error) = spawned {
                zeebx::logging!(zeebx::logging::Level::Warning, "midia", "music thread: {error}");
            }
        }
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.music_target = if playing { 1.0 } else { 0.0 };
        }
    }
}

impl Drop for UiAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A volume setting (0..=100) as a gain. Squared, because loudness is not linear: at 50 the
/// sound is about half as loud, not barely quieter.
pub fn gain(percent: u8) -> f32 {
    let x = f32::from(percent.min(100)) / 100.0;
    x * x
}

/// The local path of a `file://` URL as QML writes it (`Qt.resolvedUrl`, `zwheelAsset`), or of a
/// plain path.
pub fn local_path(url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    let Some(rest) = url.strip_prefix("file:") else {
        return Some(PathBuf::from(url));
    };
    let mut bytes = Vec::with_capacity(rest.len());
    let raw = rest.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%'
            && let Some(byte) = rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            bytes.push(byte);
            i += 3;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    let decoded = String::from_utf8(bytes).ok()?;
    Some(PathBuf::from(match decoded.strip_prefix("///") {
        // `file:///C:/…` on Windows, `file:///home/…` elsewhere.
        Some(path) if path.as_bytes().get(1) == Some(&b':') => path.to_string(),
        Some(path) => format!("/{path}"),
        // `file://server/share/…`
        None => decoded,
    }))
}

/// Duplicates a mono buffer into stereo frames.
fn stereo(mono: &[f32]) -> Vec<f32> {
    mono.iter().flat_map(|&s| [s, s]).collect()
}

/// Linear resampling of stereo frames, carried across calls so a stream has no seams.
struct Resampler {
    step: f64,
    t: f64,
    previous: [f32; 2],
}

impl Resampler {
    fn new(from: u32, to: u32) -> Resampler {
        Resampler { step: f64::from(from) / f64::from(to), t: 0.0, previous: [0.0; 2] }
    }

    fn push(&mut self, frame: [f32; 2], out: &mut Vec<f32>) {
        while self.t < 1.0 {
            let a = self.t as f32;
            out.push(self.previous[0] + (frame[0] - self.previous[0]) * a);
            out.push(self.previous[1] + (frame[1] - self.previous[1]) * a);
            self.t += self.step;
        }
        self.t -= 1.0;
        self.previous = frame;
    }
}

/// A decoded file, as stereo at `rate`.
fn sound_to_stereo(sound: &zeebx::audio::wav::Sound, rate: u32) -> Vec<f32> {
    let channels = usize::from(sound.channels.max(1));
    let sample = |i: usize| -> f32 {
        if sound.samples.is_empty() {
            sound.compact.get(i).map_or(0.0, |&s| f32::from(s) / 32768.0)
        } else {
            sound.samples.get(i).copied().unwrap_or(0.0)
        }
    };
    let frames = sound.samples.len().max(sound.compact.len()) / channels;
    let mut resampler = Resampler::new(sound.rate.max(1), rate);
    let mut out = Vec::with_capacity(frames * 2 * rate as usize / sound.rate.max(1) as usize + 4);
    for frame in 0..frames {
        let l = sample(frame * channels);
        let r = if channels > 1 { sample(frame * channels + 1) } else { l };
        resampler.push([l, r], &mut out);
    }
    out
}

/// Decodes the music a second ahead of the output, forever, until `stop`.
fn music_thread(mixer: Arc<Mutex<Mixer>>, stop: Arc<AtomicBool>, rate: u32) {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let ahead = rate as usize * 2;
    while !stop.load(Ordering::Relaxed) {
        let source = MediaSourceStream::new(Box::new(std::io::Cursor::new(MUSIC)), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("mp3");
        let probed = symphonia::default::get_probe().format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        );
        let Ok(probed) = probed else {
            zeebx::logging!(zeebx::logging::Level::Warning, "midia", "music: not an MP3");
            return;
        };
        let mut format = probed.format;
        let Some(track) = format.default_track() else {
            return;
        };
        let track_id = track.id;
        let Ok(mut decoder) =
            symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())
        else {
            return;
        };
        let mut resampler: Option<Resampler> = None;
        let mut chunk = Vec::new();
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            // Wait while a second is queued, or while the music is faded out: it is not playing,
            // and decoding ahead would only move where it resumes.
            let waiting = mixer.lock().map_or(true, |m| {
                m.music.len() >= ahead || (m.music_target == 0.0 && m.music_fade == 0.0 && !m.music.is_empty())
            });
            if waiting {
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }
            // The end of the track — or an error, which ends it too — starts it over.
            let Ok(packet) = format.next_packet() else {
                break;
            };
            if packet.track_id() != track_id {
                continue;
            }
            let Ok(decoded) = decoder.decode(&packet) else {
                continue;
            };
            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let resampler = resampler.get_or_insert_with(|| Resampler::new(spec.rate, rate));
            let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            buffer.copy_interleaved_ref(decoded);
            chunk.clear();
            for frame in buffer.samples().chunks_exact(channels) {
                let l = frame[0];
                let r = if channels > 1 { frame[1] } else { l };
                resampler.push([l, r], &mut chunk);
            }
            if let Ok(mut m) = mixer.lock() {
                m.music.extend(chunk.iter().copied());
            }
        }
    }
}

/// The synthesized cue, mono at `rate`.
///
/// Each is a few sine partials with a fast attack and an exponential decay — the vocabulary of
/// console menus: high and short to move, two rising notes to confirm, two falling to go back,
/// an arpeggio to start a game. A short echo afterwards gives them a little room.
fn synthesize(cue: Cue, rate: u32) -> Vec<f32> {
    let sr = rate as f32;
    let mut out: Vec<f32> = Vec::new();
    // A note gliding from `f0` to `f1` Hz, starting at `start` s for `length` s. `bright` adds the
    // second and third harmonics.
    let mut note = |f0: f32, f1: f32, start: f32, length: f32, amp: f32, bright: f32| {
        let s0 = (start * sr) as usize;
        let n = (length * sr) as usize;
        if out.len() < s0 + n {
            out.resize(s0 + n, 0.0);
        }
        let mut phase = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n as f32;
            phase += (f0 + (f1 - f0) * t) / sr * TAU;
            let attack = (i as f32 / (0.002 * sr)).min(1.0);
            let envelope = attack * (-t * 4.5).exp() * (1.0 - t);
            let wave = phase.sin() + bright * (0.5 * (2.0 * phase).sin() + 0.25 * (3.0 * phase).sin());
            out[s0 + i] += wave * envelope * amp;
        }
    };
    match cue {
        Cue::Move => note(1760.0, 1480.0, 0.0, 0.045, 0.16, 0.3),
        Cue::Navigate => note(1320.0, 1250.0, 0.0, 0.035, 0.12, 0.2),
        Cue::Toggle => {
            note(990.0, 990.0, 0.0, 0.035, 0.13, 0.4);
            note(1480.0, 1480.0, 0.03, 0.05, 0.11, 0.3);
        }
        Cue::Tab => {
            note(520.0, 780.0, 0.0, 0.09, 0.12, 0.1);
            note(780.0, 1040.0, 0.05, 0.11, 0.09, 0.1);
        }
        Cue::Confirm => {
            note(880.0, 880.0, 0.0, 0.08, 0.16, 0.35);
            note(1318.5, 1318.5, 0.055, 0.2, 0.16, 0.35);
        }
        Cue::Back => {
            note(783.99, 783.99, 0.0, 0.08, 0.14, 0.3);
            note(523.25, 523.25, 0.055, 0.16, 0.14, 0.3);
        }
        Cue::Open => {
            note(392.0, 660.0, 0.0, 0.12, 0.15, 0.2);
            note(990.0, 990.0, 0.08, 0.16, 0.07, 0.4);
        }
        Cue::Launch => {
            for (i, f) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate() {
                note(f, f, i as f32 * 0.07, 0.5, 0.12, 0.3);
            }
            note(1568.0, 1568.0, 0.28, 0.7, 0.07, 0.2);
        }
        Cue::Error => {
            note(196.0, 180.0, 0.0, 0.11, 0.2, 0.6);
            note(196.0, 180.0, 0.13, 0.14, 0.2, 0.6);
        }
        // A bubble: a pure tone gliding fast upwards, and a soft tick as it breaks.
        Cue::Pop => {
            note(260.0, 1150.0, 0.0, 0.07, 0.24, 0.0);
            note(1700.0, 1600.0, 0.045, 0.03, 0.05, 0.2);
        }
    }
    // The room: two echoes, quieter each time.
    let delay = (0.075 * sr) as usize;
    out.resize(out.len() + delay * 3, 0.0);
    for i in delay..out.len() {
        out[i] += out[i - delay] * 0.22;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_is_short_and_never_clips() {
        for cue in Cue::ALL {
            let sound = synthesize(cue, 48_000);
            assert!(!sound.is_empty());
            assert!(sound.len() < 48_000 * 2, "{cue:?} is over two seconds");
            let peak = sound.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.02 && peak < 1.0, "{cue:?} peaks at {peak}");
        }
    }

    #[test]
    fn names_round_trip() {
        for name in ["move", "navigate", "tab", "confirm", "back", "launch", "open", "toggle", "error", "pop"] {
            assert!(Cue::from_name(name).is_some(), "{name}");
        }
        assert_eq!(Cue::from_name("nope"), None);
    }

    #[test]
    fn resampling_keeps_the_length_ratio() {
        let mut r = Resampler::new(44_100, 48_000);
        let mut out = Vec::new();
        for _ in 0..44_100 {
            r.push([0.5, -0.5], &mut out);
        }
        let frames = out.len() / 2;
        assert!((47_990..=48_010).contains(&frames), "{frames}");
    }

    #[test]
    fn file_urls_become_paths() {
        if cfg!(windows) {
            assert_eq!(local_path("file:///C:/Z%20Wheel/a.wav"), Some(PathBuf::from("C:/Z Wheel/a.wav")));
        }
        assert_eq!(local_path("file:///home/me/a%23b.wav"), Some(PathBuf::from("/home/me/a#b.wav")));
        assert_eq!(local_path("file://server/share/a.wav"), Some(PathBuf::from("//server/share/a.wav")));
        assert_eq!(local_path("/plain/path.wav"), Some(PathBuf::from("/plain/path.wav")));
        assert_eq!(local_path(""), None);
    }

    #[test]
    fn every_built_in_file_decodes_short_and_at_the_synthesized_level() {
        for cue in Cue::ALL {
            let Some(bytes) = builtin(cue) else {
                continue;
            };
            let sound = decode_file(bytes, 48_000, FILE_GAIN).unwrap_or_else(|e| panic!("{cue:?}: {e}"));
            let seconds = sound.len() as f32 / 2.0 / 48_000.0;
            assert!(seconds > 0.02 && seconds < 0.5, "{cue:?} lasts {seconds}s");
            let peak = sound.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.1 && peak < 0.45, "{cue:?} peaks at {peak}");
        }
        // The cues a held direction repeats stay under a tenth of a second.
        for cue in [Cue::Move, Cue::Navigate] {
            let sound = decode_file(builtin(cue).unwrap(), 48_000, FILE_GAIN).unwrap();
            assert!((sound.len() as f32 / 2.0 / 48_000.0) < 0.1, "{cue:?}");
        }
    }

    #[test]
    fn the_music_is_an_mp3_the_decoder_reads() {
        assert!(zeebx::audio::mp3::probe(MUSIC).is_some());
    }

    #[test]
    fn the_mixer_fades_the_music_in() {
        let mut mixer = Mixer {
            cues: Vec::new(),
            synthesized: Vec::new(),
            voices: Vec::new(),
            effects_gain: 1.0,
            music_volume: 1.0,
            music_fade: 0.0,
            music_target: 1.0,
            music: std::iter::repeat_n(0.5, 96_000).collect(),
        };
        let mut out = vec![0.0; 2 * 4800];
        mixer.render(&mut out, 48_000);
        // A tenth of a second into a 0.8 s fade: quiet, and rising.
        assert!(out[2] < out[out.len() - 2]);
        assert!(out[out.len() - 2] < 0.1);
    }
}
