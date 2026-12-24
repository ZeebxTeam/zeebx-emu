//! Desktop input: the host's controllers, the Wii Remotes and the motion sensors, read through
//! each port's mapping.
//!
//! It came out of the egui `App` so the Qt window builds the controller and the Boomerang motion
//! the same way — see `docs/implementation/21-qt-migration.md`, phase 1. The keyboard is the
//! only part each window reads on its own: it hands over the set of pressed keys, as `egui::Key`,
//! and the mapping is checked against it.

use std::collections::HashSet;

use crate::input::bindings::{Controls, Device, MotionCalibration, Source};
use crate::input::gamepads::Gamepads;
use crate::input::real_boomerang::{RealBoomerangState, RealBoomerangs};
use crate::input::sensors::{SensorState, Sensors};
use crate::input::wiimote::{WiimoteState, Wiimotes};
use crate::input::{PORTS, Pad};
use crate::ui::settings::Shortcuts;

/// Nintendo's VID, whose controllers have their length along Y. See
/// [`DesktopInput::port_motion`].
const VENDOR_NINTENDO: u16 = 0x057e;

/// Sony's VID. A DualShock 4 lying face up on the table measures about
/// `[0.04, 0.98, 0.19] g` on Linux: its Y is the face normal (Y-up) and its Z is
/// the in-plane width, while the Boomerang frame is Z-up out of the face. Rotate
/// the Sony frame into the Boomerang frame, keeping it right-handed:
/// `[x, -z, y]`.
const VENDOR_SONY: u16 = 0x054c;

/// A right-handed frame used by a motion sensor, named after the family it comes from.
///
/// The Boomerang frame is `X` = length, `Y` = in-plane width, `Z` = out of the button face. Each
/// family's evdev frame differs, so the conversion is measured, not guessed: see the measured
/// table in `docs/implementation/20-boomerang-and-wii-remote.md` for the source of each mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionFrame {
    /// Real receiver / already-Boomerang axes.
    Boomerang,
    /// Wii Remote: kernel `Y` is the long axis, `X` the width, `Z` the face normal.
    WiiRemote,
    /// Sony DS3/DS4/DualSense: `Y` is the face normal, `Z` the in-plane width.
    Sony,
    /// Nintendo Pro Controller: length along `Y`, like the Wii Remote, opposite sign on `X`.
    Nintendo,
    /// Not measured yet; pass through until someone measures it.
    Unknown,
}

impl MotionFrame {
    /// A short label for diagnostics, naming the measured mapping.
    pub fn name(self) -> &'static str {
        match self {
            Self::Boomerang => "Boomerang (identity)",
            Self::WiiRemote => "Wii Remote [y, -x, z]",
            Self::Sony => "Sony [x, -z, y]",
            Self::Nintendo => "Nintendo [-y, x, z]",
            Self::Unknown => "unknown (pass-through)",
        }
    }
}

/// One place to turn any device frame into the Boomerang frame.
///
/// **Every entry is a signed permutation with determinant `+1`.** Swapping two axes without
/// negating one mirrors left and right.
pub fn to_boomerang(frame: MotionFrame, raw: [f32; 3]) -> [f32; 3] {
    match frame {
        MotionFrame::Boomerang => raw,
        MotionFrame::WiiRemote => [raw[1], -raw[0], raw[2]],
        MotionFrame::Sony => [raw[0], -raw[2], raw[1]],
        MotionFrame::Nintendo => [-raw[1], raw[0], raw[2]],
        MotionFrame::Unknown => raw,
    }
}

/// Which frame a port's sensor reports in.
pub fn frame_for_sensor(sensor: &PortSensor) -> MotionFrame {
    match sensor {
        PortSensor::RealBoomerang(_) => MotionFrame::Boomerang,
        PortSensor::Wiimote(_) => MotionFrame::WiiRemote,
        PortSensor::Controller(s) if s.vendor == VENDOR_SONY => MotionFrame::Sony,
        PortSensor::Controller(s) if s.vendor == VENDOR_NINTENDO => MotionFrame::Nintendo,
        _ => MotionFrame::Unknown,
    }
}

/// The motion of a port without a sensor: still, face up.
pub const AT_REST: [f32; 3] = [0.0, 0.0, 1.0];

/// Where a port's Boomerang motion comes from. See [`DesktopInput::port_sensor`].
pub enum PortSensor {
    RealBoomerang(RealBoomerangState),
    Wiimote(WiimoteState),
    Controller(SensorState),
    /// A chosen controller that has no motion sensor, by its name in the list.
    NoSensor(String),
    Off,
}

impl PortSensor {
    /// What to say about the sensor, on the controls screen and in the calibration notice.
    pub fn describe(&self, catalog: &crate::ui::i18n::Catalog) -> String {
        let (key_id, name) = match self {
            Self::RealBoomerang(b) if b.permission_denied => {
                ("controls.boomerang.sensor_denied", "Real Boomerang")
            }
            Self::RealBoomerang(b) if b.with_accelerometer => {
                ("controls.boomerang.sensor", "Real Boomerang")
            }
            Self::RealBoomerang(_) => ("controls.boomerang.sensor_waiting", "Real Boomerang"),
            Self::Wiimote(w) if w.with_accelerometer => ("controls.boomerang.sensor", "Wii Remote"),
            Self::Wiimote(_) => ("controls.boomerang.sensor_waiting", "Wii Remote"),
            Self::Controller(s) if s.permission_denied => {
                ("controls.boomerang.sensor_denied", s.name.as_str())
            }
            Self::Controller(s) if s.has_reading => ("controls.boomerang.sensor", s.name.as_str()),
            Self::Controller(s) => ("controls.boomerang.sensor_waiting", s.name.as_str()),
            Self::NoSensor(name) => ("controls.boomerang.no_sensor", name.as_str()),
            Self::Off => ("controls.boomerang.no_device", ""),
        };
        catalog.get(key_id).replace("{nome}", name)
    }

    /// The measured acceleration, once the sensor has sent any.
    pub fn acceleration(&self) -> Option<[f32; 3]> {
        match self {
            Self::RealBoomerang(b) if b.with_accelerometer => Some(b.acceleration),
            Self::Wiimote(wiimote) if wiimote.with_accelerometer => Some(wiimote.acceleration),
            Self::Controller(sensor) if sensor.has_reading => Some(sensor.acceleration),
            _ => None,
        }
    }

    /// Why the sensor has no reading, for the diagnostics.
    pub fn state_label(&self) -> &'static str {
        match self {
            Self::RealBoomerang(b) if b.permission_denied => "permission denied",
            Self::RealBoomerang(b) if b.with_accelerometer => "reading",
            Self::RealBoomerang(_) => "no reading yet",
            Self::Wiimote(w) if w.with_accelerometer => "reading",
            Self::Wiimote(_) => "no reading yet",
            Self::Controller(s) if s.permission_denied => "permission denied",
            Self::Controller(s) if s.has_reading => "reading",
            Self::Controller(_) => "no reading yet",
            Self::NoSensor(_) => "no sensor on this controller",
            Self::Off => "no controller",
        }
    }
}

/// The canonical spelling of a keyboard key, for comparing a stored mapping with the keys that
/// are down now.
///
/// egui has two spellings for the arrows (`ArrowUp` and the captured `Up`); both name the same
/// key. Anything egui does not know — a layout character such as `ç` on an ABNT2 keyboard — is
/// kept as its lowercase character, so pressing it with or without Shift maps the same button.
pub fn canonical_key_name(name: &str) -> String {
    if let Some(key) = egui::Key::from_name(name) {
        return key.name().to_string();
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(character), None) => character.to_lowercase().collect(),
        _ => name.to_string(),
    }
}

/// Whether a keyboard source of the mapping is pressed.
///
/// **The comparison is by canonical key name, never by the raw text.** The same button shows up
/// with two spellings in `settings.json`: the factory mapping writes `ArrowUp`
/// (`input/bindings.rs`), and a key captured on the controls screen writes `egui::Key::name()`,
/// which is `Up`. `from_name` accepts both. Keys outside egui's table, such as `ç`, use the
/// lowercase character itself. The first version of the Qt window compared the text, and the
/// keyboard dpad did not reach the games - only the Z-Wheel, which navigates by BREW keys and not
/// by the controller.
pub fn key_pressed(source: &Source, key_events: &HashSet<String>) -> bool {
    match source {
        Source::Key { name } => key_events.contains(&canonical_key_name(name)),
        _ => false,
    }
}

pub struct DesktopInput {
    /// The real controllers connected to the computer.
    pub gamepads: Gamepads,
    /// The real Boomerang receiver (`15a2:0003`), read through hidraw.
    pub real_boomerangs: RealBoomerangs,
    /// The Wii Remotes: controllers mappable like the others, with their accelerometer.
    pub wiimotes: Wiimotes,
    /// The motion sensors of the other controllers, which feed the port's Boomerang.
    pub sensors: Sensors,
}

impl DesktopInput {
    pub fn start() -> Self {
        Self {
            gamepads: Gamepads::default(),
            real_boomerangs: RealBoomerangs::start(),
            wiimotes: Wiimotes::start(),
            sensors: Sensors::start(),
        }
    }

    /// The state of each port enabled now, built from its mapping.
    ///
    /// A disabled port does not go in: what comes out of here is the `(port, controller)` pairs of
    /// the enabled ones, and that is what the session hands to the game.
    ///
    /// What belongs to a shortcut — see [`Shortcuts::reserved`] — does not go in: the fast-forward
    /// key or button does not press anything in the game.
    pub fn pads(
        &mut self,
        controls: &Controls,
        shortcuts: &Shortcuts,
        key_events: &HashSet<String>,
    ) -> Vec<(usize, Pad)> {
        self.gamepads.poll();
        controls
            .enabled_players()
            .map(|(port, _)| (port, self.pad(controls, shortcuts, port, key_events)))
            .collect()
    }

    /// Whether each port's turbo key is pressed: the keyboard key, or the button on that port's
    /// controller. See [`crate::speed::turbo::TURBO_BUTTON`].
    pub fn turbos(&self, controls: &Controls, key_events: &HashSet<String>) -> [bool; PORTS] {
        std::array::from_fn(|port| {
            let Some(player) = controls.player(port).filter(|j| j.enabled) else {
                return false;
            };
            let device = player.device.as_deref();
            let wiimote = self.port_wiimote(controls, port);
            let real_boomerang = self.port_real_boomerang(controls, port);
            player
                .sources(crate::speed::turbo::TURBO_BUTTON)
                .iter()
                .any(|source| {
                    key_pressed(source, key_events)
                        || self.gamepads.is_active(device, port, source)
                        || wiimote.is_some_and(|w| w.source_active(source))
                        || real_boomerang
                            .as_ref()
                            .is_some_and(|b| b.source_active(source))
                })
        })
    }

    /// Whether any of the `sources` shortcuts is pressed now: the key, or the button on any
    /// connected controller. The caller already did this round's `poll`, in [`DesktopInput::pads`].
    pub fn shortcut_pressed(&self, sources: &[Source], key_events: &HashSet<String>) -> bool {
        sources
            .iter()
            .any(|source| key_pressed(source, key_events) || self.gamepads.any_active(source))
    }

    /// The state of a port's controller, built from its mapping.
    ///
    /// The keyboard and the controller are queried together: whoever has both can use both, and
    /// that is what having more than one source per button means.
    pub fn pad(
        &self,
        controls: &Controls,
        shortcuts: &Shortcuts,
        port: usize,
        key_events: &HashSet<String>,
    ) -> Pad {
        let Some(player) = controls.player(port) else {
            return Pad::default();
        };
        let device = player.device.as_deref();
        let gamepads = &self.gamepads;
        // The Wii Remote does not go through gilrs: its buttons are sources of their own (`WiiA`,
        // `Wii1`…), read from the state its thread keeps.
        let wiimote = self.port_wiimote(controls, port);
        let real_boomerang = self.port_real_boomerang(controls, port);
        let mut pad = player.pad(
            |source| {
                !shortcuts.reserved().any(|reserved| reserved == source)
                    && (key_pressed(source, key_events)
                        || gamepads.is_active(device, port, source)
                        || wiimote.is_some_and(|w| w.source_active(source))
                        || real_boomerang
                            .as_ref()
                            .is_some_and(|b| b.source_active(source)))
            },
            |axis| gamepads.value(device, port, axis),
        );
        // A Boomerang with no chosen controller takes the Wii Remote whose turn it is, and then
        // the port's mapping is the keyboard one, with none of its buttons: the buttons are added
        // through this table, which is the Wii Remote's default mapping.
        if let (None, Some(wiimote)) = (device, wiimote) {
            const WIIMOTE_MAP: [(&str, &str); 9] = [
                ("up", "up"),
                ("down", "down"),
                ("left", "left"),
                ("right", "right"),
                ("1", "b1"),
                ("a", "b1"),
                ("2", "b2"),
                ("b", "b2"),
                ("home", "back"),
            ];
            for (theirs, ours) in WIIMOTE_MAP {
                if wiimote.pressed(theirs)
                    && let Some(index) = Pad::button_by_name(ours)
                {
                    pad.press(index, true);
                }
            }
        }
        pad
    }

    /// A port's Wii Remote: the one chosen in the controller list, or, on a Boomerang port with no
    /// chosen controller, the first Wii Remote for the first Boomerang and the second for the
    /// second. With another controller chosen, none.
    pub fn port_wiimote(&self, controls: &Controls, port: usize) -> Option<WiimoteState> {
        let player = controls.player(port)?;
        if let Some(chosen) = player.device.as_deref() {
            return self.wiimotes.state(Wiimotes::index_of_name(chosen)?);
        }
        if player.device_kind != Device::Boomerang {
            return None;
        }
        let boomerangs: Vec<usize> = controls
            .enabled_players()
            .filter(|(_, player)| player.device_kind == Device::Boomerang)
            .map(|(index, _)| index)
            .collect();
        let order = boomerangs.iter().position(|&p| p == port)?;
        self.wiimotes.state(order)
    }

    /// A real Boomerang receiver: the one chosen in the controller list or by
    /// the "Real Boomerang mode" checkbox. Nothing is auto-selected; that
    /// keeps the checkbox authoritative and leaves the Wii Remote fallback
    /// untouched when it is off.
    pub fn port_real_boomerang(
        &self,
        controls: &Controls,
        port: usize,
    ) -> Option<RealBoomerangState> {
        let player = controls.player(port)?;
        let chosen = player.device.as_deref()?;
        let index = RealBoomerangs::index_of_name(chosen)?;
        self.real_boomerangs.state(index)
    }

    /// The motion sensor that feeds a port's Boomerang.
    ///
    /// **It is the one of the controller chosen on the port**, whatever it is: a Wii Remote, a Pro
    /// Controller, a DualShock. Before, a Boomerang port always looked for a Wii Remote, and
    /// whoever chose another controller with a sensor saw the Boomerang standing still. With no
    /// chosen controller, the Wii Remote whose turn it is counts — the first for the first
    /// Boomerang.
    pub fn port_sensor(&self, controls: &Controls, port: usize) -> PortSensor {
        let Some(player) = controls.player(port) else {
            return PortSensor::Off;
        };
        if let Some(state) = self.port_real_boomerang(controls, port) {
            return PortSensor::RealBoomerang(state);
        }
        let chosen = player.device.as_deref();
        if chosen.is_none_or(|name| Wiimotes::index_of_name(name).is_some()) {
            return match self.port_wiimote(controls, port) {
                Some(wiimote) => PortSensor::Wiimote(wiimote),
                None => PortSensor::Off,
            };
        }
        let Some((name, vendor, product, order)) = self.gamepads.identity(chosen, port) else {
            return PortSensor::Off;
        };
        match self.sensors.for_controller(&name, vendor, product, order) {
            Some(sensor) => PortSensor::Controller(sensor),
            None => PortSensor::NoSensor(chosen.unwrap_or(&name).to_string()),
        }
    }

    /// The acceleration a port's Boomerang feels. Without a sensor, still and face up.
    ///
    /// **The Boomerang's length is its X; the Wii Remote's is its Y.** Crash Nitro Kart tells you
    /// to hold the Boomerang lying flat, with both hands and the face toward the player, and turn
    /// it like a steering wheel: the steering is the angle of gravity between X and Y. With the
    /// axes passed straight through, a Wii Remote held the same way put gravity on the wrong axis,
    /// and the kart turned at random. The face is the same on both, so Z stays, and X and Y swap
    /// places.
    ///
    /// The sign of X was set by hand, in Crash Nitro Kart: with the Boomerang's X opposite to the
    /// Wii Remote's Y, turning the wheel to the right took the kart to the left.
    ///
    /// The measured frames live in [`MotionFrame`] and [`to_boomerang`]: Sony `[x, -z, y]`,
    /// Nintendo `[-y, x, z]`, Wii Remote `[kernel_y, -kernel_x, kernel_z]`, real receiver identity.
    /// Other families pass straight through until someone measures them.
    pub fn port_motion(&self, controls: &Controls, port: usize) -> [f32; 3] {
        let sensor = self.port_sensor(controls, port);
        let Some(raw) = sensor.acceleration() else {
            return AT_REST;
        };
        // Orientation comes before calibration: the calibration is stored against the
        // Boomerang frame, not against whatever the controller's driver reports.
        let raw = to_boomerang(frame_for_sensor(&sensor), raw);
        let raw = if matches!(sensor, PortSensor::RealBoomerang(_))
            && controls.player(port).is_some_and(|player| {
                player.motion_calibration != MotionCalibration::default()
                    && player.motion_calibration.units_per_g_mg == 0
            })
        {
            // A calibration saved before the receiver's units were corrected was computed
            // with 60 units/g. Feed it the same scale so it still maps rest to 1 g.
            let legacy = crate::input::real_boomerang::UNITS_PER_G / 60.0;
            [raw[0] * legacy, raw[1] * legacy, raw[2] * legacy]
        } else {
            raw
        };
        let [x, y, z] = controls.player(port).map_or(raw, |player| {
            player.apply_motion_gain(player.motion_calibration.apply(raw))
        });
        [x, y, z]
    }

    /// One-line diagnostic of a port's motion path, for `zeebx controls`: the frame mapping,
    /// driver raw g, oriented pre-calibration g, mapped+gain output, calibration bias/scale
    /// markers, gain and the sensor state/reason.
    pub fn port_motion_diagnostic(&self, controls: &Controls, port: usize) -> String {
        let player = controls.player(port);
        let sensor = self.port_sensor(controls, port);
        let frame = frame_for_sensor(&sensor).name();
        let driver = sensor.acceleration();
        let raw = self.raw_port_motion(controls, port);
        let mapped = self.port_motion(controls, port);
        let calibration = player.map_or_else(MotionCalibration::default, |p| p.motion_calibration);
        let gain = player.map_or(100, |p| p.motion_gain_percent);
        let vector = |name: &str, value: Option<[f32; 3]>| match value {
            Some([x, y, z]) => format!("{name} [{x:+.2} {y:+.2} {z:+.2}] g"),
            None => format!("{name} none"),
        };
        format!(
            "frame {frame}; {}; {}; mapped [{:+.2} {:+.2} {:+.2}] g; bias [{:+} {:+} {:+}] mg; scale {} mg/g; calibration units {} mg/g; gain {gain}%; state {}",
            vector("driver", driver),
            vector("raw", raw),
            mapped[0],
            mapped[1],
            mapped[2],
            calibration.zero_mg[0],
            calibration.zero_mg[1],
            calibration.zero_mg[2],
            calibration.scale_mg,
            calibration.units_per_g_mg,
            sensor.state_label(),
        )
    }

    /// The motion of all ports, in their order.
    pub fn motions(&self, controls: &Controls) -> [[f32; 3]; PORTS] {
        std::array::from_fn(|port| self.port_motion(controls, port))
    }

    /// The acceleration the port's sensor measures, without calibration.
    pub fn raw_port_motion(&self, controls: &Controls, port: usize) -> Option<[f32; 3]> {
        let sensor = self.port_sensor(controls, port);
        let raw = sensor.acceleration()?;
        Some(to_boomerang(frame_for_sensor(&sensor), raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arrow triggers the dpad with both spellings `settings.json` can have.
    #[test]
    fn the_arrow_triggers_the_mapping_in_both_spellings() {
        let pressed = HashSet::from([canonical_key_name("ArrowUp")]);
        assert!(
            key_pressed(&Source::key("ArrowUp"), &pressed),
            "the factory one"
        );
        assert!(
            key_pressed(&Source::key("Up"), &pressed),
            "the captured one"
        );
        assert!(!key_pressed(&Source::key("ArrowDown"), &pressed));
        assert!(
            !key_pressed(&Source::button("DPadUp"), &pressed),
            "a button is not a key"
        );
    }

    /// A non-egui layout key such as cedilla on an ABNT2 keyboard maps by its lowercase
    /// character, with or without Shift.
    #[test]
    fn a_layout_character_maps_by_its_lowercase_character() {
        let pressed = HashSet::from([canonical_key_name("ç")]);
        assert!(key_pressed(&Source::key("ç"), &pressed));
        assert!(key_pressed(&Source::key("Ç"), &pressed));
        assert!(!key_pressed(&Source::key("C"), &pressed));
    }
    /// A DualShock 4 lying flat face-up has gravity on Y; after the rotation the
    /// Boomerang frame sees it on Z, as the real receiver does.
    #[test]
    fn dualshock4_face_up_uses_the_boomerang_frame() {
        let raw = [0.036995, 0.982178, 0.189209];
        let oriented = to_boomerang(MotionFrame::Sony, raw);
        assert!((oriented[0] - raw[0]).abs() < 1e-6);
        assert!((oriented[1] + raw[2]).abs() < 1e-6);
        assert!((oriented[2] - raw[1]).abs() < 1e-6);
        let calibration = MotionCalibration::from_rest(oriented).expect("face up is accepted");
        let rest = calibration.apply(oriented);
        assert!(rest[0].abs() < 1e-3 && rest[1].abs() < 1e-3 && (rest[2] - 1.0).abs() < 1e-3);
    }

    /// The DualShock 3 shares Sony's frame: face up is on Y, the wheel is on −Z.
    #[test]
    fn dualshock3_uses_the_sony_frame() {
        let raw = [-0.11, 1.02, 0.13];
        let oriented = to_boomerang(MotionFrame::Sony, raw);
        let calibration = MotionCalibration::from_rest(oriented).expect("face up is accepted");
        let rest = calibration.apply(oriented);
        assert!(rest[0].abs() < 0.05 && rest[1].abs() < 0.05 && (rest[2] - 1.0).abs() < 0.05);
        // Wheel: gravity moves to Boomerang Y, with a small Z component left over.
        let wheel = to_boomerang(MotionFrame::Sony, [-0.14, 0.22, -0.96]);
        assert!(wheel[1] > 0.8 && wheel[2] > 0.0 && wheel[2] < 0.5, "{wheel:?}");
    }

    /// Every measured frame is a rotation: same length, determinant +1, and never a mirror.
    #[test]
    fn the_measured_frames_are_right_handed() {
        let frames = [
            (MotionFrame::Boomerang, "Boomerang"),
            (MotionFrame::WiiRemote, "Wii Remote"),
            (MotionFrame::Sony, "Sony"),
            (MotionFrame::Nintendo, "Nintendo"),
        ];
        for (frame, name) in frames {
            let columns = [
                to_boomerang(frame, [1.0, 0.0, 0.0]),
                to_boomerang(frame, [0.0, 1.0, 0.0]),
                to_boomerang(frame, [0.0, 0.0, 1.0]),
            ];
            let length = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            for column in columns {
                assert!((length(column) - 1.0).abs() < 1e-6, "{name} column {column:?}");
            }
            let det = columns[0][0] * columns[1][1] * columns[2][2]
                + columns[0][1] * columns[1][2] * columns[2][0]
                + columns[0][2] * columns[1][0] * columns[2][1]
                - columns[0][2] * columns[1][1] * columns[2][0]
                - columns[0][1] * columns[1][0] * columns[2][2]
                - columns[0][0] * columns[1][2] * columns[2][1];
            assert!((det - 1.0).abs() < 1e-6, "{name} determinant {det}");
        }
    }

    #[test]
    fn the_motion_frame_diagnostic_names_the_mappings() {
        assert_eq!(MotionFrame::Boomerang.name(), "Boomerang (identity)");
        assert_eq!(MotionFrame::WiiRemote.name(), "Wii Remote [y, -x, z]");
        assert_eq!(MotionFrame::Sony.name(), "Sony [x, -z, y]");
        assert_eq!(MotionFrame::Nintendo.name(), "Nintendo [-y, x, z]");
        assert_eq!(MotionFrame::Unknown.name(), "unknown (pass-through)");
    }
}
