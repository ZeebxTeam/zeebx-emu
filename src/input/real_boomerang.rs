//! The real Zeebo Boomerang receiver, read directly from Linux hidraw.
//!
//! The receiver (`15a2:0003`) only starts sending accelerometer data after the
//! console's activation output report:
//!
//! - 7-byte report: `00 78 00 03 00 00 00` (`right=0x7800`, `left=0x0300`,
//!   little-endian; the games send this through `IHIDDevice::Rumble`).
//! - Because the HID descriptor has no numbered reports and the receiver has
//!   no OUT endpoint, Linux's `hidraw` write takes the first byte as the
//!   report number. The 8-byte write is therefore `00` + the 7-byte report.
//!
//! Activated reports are 10 bytes: X, Y, Z (center 0x80, about 45.3 units per g),
//! metadata/counter, then the generic HID hat and 12 buttons in the last two
//! bytes. The real receiver's frame already matches the emulator's Boomerang
//! frame (X = length, Z = face normal), so axes are passed through.
//!
//! Outside Linux there is no reading: [`RealBoomerangs::state`] returns `None`.
//! On Linux the node usually starts as `0600 root:root`; [`permission_denied`]
//! tells the interface when a udev rule is needed, just like the other motion
//! sensors.
//!
//! [`permission_denied`]: RealBoomerangState::permission_denied

use std::sync::{Arc, Mutex, OnceLock};

use crate::input::bindings::Source;
use crate::video::icon::{self, Image};

/// USB vendor and product of the Freescale/TecToy Boomerang receiver.
pub const VENDOR: u16 = 0x15A2;
pub const PRODUCT: u16 = 0x0003;

/// Size of one activated input report.
pub const REPORT_LEN: usize = 10;

/// HID report descriptor sends the accelerometer centered at 0x80.
pub const CENTER: f32 = 128.0;

/// Measured scale of the receiver: about 45.3 units per g, the median gravity magnitude of the
/// marked capture. The old 60 came from the games' packet units and left gravity at 0.77 g, which
/// kept steering short of full travel and made Crash Nitro Kart's calibration fragile.
pub const UNITS_PER_G: f32 = 45.3;

/// [`UNITS_PER_G`] in thousandths, for the saved calibration.
pub const UNITS_PER_G_MG: i32 = 45_300;

/// 8-byte write to Linux hidraw: Report ID 0 followed by the 7-byte activation
/// report `00 78 00 03 00 00 00`.
pub const ACTIVATION: [u8; 8] = [0x00, 0x00, 0x78, 0x00, 0x03, 0x00, 0x00, 0x00];

/// What a real Boomerang is doing right now.
#[derive(Debug, Clone, PartialEq)]
pub struct RealBoomerangState {
    /// Acceleration in g in the Boomerang's frame: X = length, Y = in-plane
    /// width, Z = out of the button face. At rest face up, Z is about +1 g.
    pub acceleration: [f32; 3],
    /// HID buttons 1..12, bit 0 for button 1. Button 10 is HOME on the shell.
    pub buttons: u16,
    /// HID hat switch: 0 = centered, 1 = up, 2 = up-right, 3 = right,
    /// 4 = down-right, 5 = down, 6 = down-left, 7 = left, 8 = up-left.
    pub hat: u8,
    /// Whether an activated report has been received.
    pub with_accelerometer: bool,
    /// The node exists but could not be opened; the interface can show the
    /// udev rule that unlocks it.
    pub permission_denied: bool,
}

impl Default for RealBoomerangState {
    fn default() -> Self {
        Self {
            acceleration: [0.0, 0.0, 1.0],
            buttons: 0,
            hat: 0,
            with_accelerometer: false,
            permission_denied: false,
        }
    }
}

/// The mapping source names of the physical buttons, in the same style as the
/// Wii Remote's `WiiUp`, `Wii1`, etc.
pub const SOURCES: [&str; 7] = [
    "BoomerangUp",
    "BoomerangDown",
    "BoomerangLeft",
    "BoomerangRight",
    "Boomerang1",
    "Boomerang2",
    "BoomerangHome",
];

fn source_physical_name(source: &str) -> Option<&'static str> {
    Some(match source {
        "BoomerangUp" => "up",
        "BoomerangDown" => "down",
        "BoomerangLeft" => "left",
        "BoomerangRight" => "right",
        "Boomerang1" => "1",
        "Boomerang2" => "2",
        "BoomerangHome" => "home",
        _ => return None,
    })
}

impl RealBoomerangState {
    /// Whether a source of the mapping is a button pressed on this controller.
    pub fn source_active(&self, source: &Source) -> bool {
        match source {
            Source::Button { name } => source_physical_name(name).is_some_and(|n| self.pressed(n)),
            _ => false,
        }
    }

    /// The first pressed mappable button, for the controls screen to capture.
    pub fn first_source(&self) -> Option<Source> {
        SOURCES
            .iter()
            .find(|name| self.source_active(&Source::button(name)))
            .map(|name| Source::button(name))
    }

    /// Whether a named physical button is pressed.
    ///
    /// `1`..`12`, `home` (button 10), and the four cardinal directions follow
    /// from the hat, including both directions of a diagonal.
    pub fn pressed(&self, name: &str) -> bool {
        match name {
            "home" => self.buttons & (1 << 9) != 0,
            _ => {
                if let Ok(number) = name.parse::<u8>()
                    && (1..=12).contains(&number)
                {
                    return self.buttons & (1 << (number - 1)) != 0;
                }
                self.directions().iter().any(|d| *d == name)
            }
        }
    }

    /// Cardinal directions present in the hat switch.
    pub fn directions(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        match self.hat {
            1 => out.push("up"),
            2 => out.extend(["up", "right"]),
            3 => out.push("right"),
            4 => out.extend(["right", "down"]),
            5 => out.push("down"),
            6 => out.extend(["down", "left"]),
            7 => out.push("left"),
            8 => out.extend(["left", "up"]),
            _ => {}
        }
        out
    }

    /// Names of all pressed buttons and directions, for logs and diagnostics.
    pub fn pressed_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for number in 1..=12u8 {
            if self.buttons & (1 << (number - 1)) != 0 {
                out.push(if number == 10 {
                    "home".to_string()
                } else {
                    number.to_string()
                });
            }
        }
        out.extend(self.directions().iter().map(|d| (*d).to_string()));
        out
    }
}

/// Low-pass and hysteresis on the accelerometer, to keep the small report jitter from looking like
/// motion while the controller is being held still for calibration, without adding noticeable lag
/// when the controller is actually tilted.
pub struct MotionFilter {
    smooth: [f32; 3],
    published: [f32; 3],
    ready: bool,
}

impl MotionFilter {
    /// Exponential smoothing per report; at 125 Hz the response is about 50 ms.
    const ALPHA: f32 = 0.35;
    /// Output only moves when the smoothed value differs by more than about one raw count.
    const HYSTERESIS_G: f32 = 0.02;

    pub fn new() -> Self {
        Self {
            smooth: [0.0, 0.0, 1.0],
            published: [0.0, 0.0, 1.0],
            ready: false,
        }
    }

    pub fn update(&mut self, raw: [f32; 3]) -> [f32; 3] {
        if !self.ready {
            self.smooth = raw;
            self.published = raw;
            self.ready = true;
            return raw;
        }
        for axis in 0..3 {
            self.smooth[axis] += (raw[axis] - self.smooth[axis]) * Self::ALPHA;
            if (self.smooth[axis] - self.published[axis]).abs() > Self::HYSTERESIS_G {
                self.published[axis] = self.smooth[axis];
            }
        }
        self.published
    }
}

impl Default for MotionFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// Decode one activated 10-byte hidraw report.
pub fn parse_report(report: &[u8]) -> Option<RealBoomerangState> {
    if report.len() < REPORT_LEN {
        return None;
    }
    let raw = &report[..REPORT_LEN];
    let x = (raw[0] as f32 - CENTER) / UNITS_PER_G;
    let y = (raw[1] as f32 - CENTER) / UNITS_PER_G;
    let z = (raw[2] as f32 - CENTER) / UNITS_PER_G;
    // b8: hat in the low nibble, buttons 1..4 in the high nibble.
    // b9: buttons 5..12, low bit = button 5.
    let buttons = (((raw[8] >> 4) & 0x0f) as u16) | ((raw[9] as u16) << 4);
    Some(RealBoomerangState {
        acceleration: [x, y, z],
        buttons,
        hat: raw[8] & 0x0f,
        with_accelerometer: true,
        permission_denied: false,
    })
}

/// The receivers found, in node order.
#[derive(Clone, Default)]
pub struct RealBoomerangs {
    states: Arc<Mutex<Vec<(std::path::PathBuf, RealBoomerangState)>>>,
}

impl RealBoomerangs {
    /// Starts looking for receivers in the background.
    pub fn start() -> Self {
        let boomerangs = Self::default();
        #[cfg(target_os = "linux")]
        {
            let states = boomerangs.states.clone();
            let _ = std::thread::Builder::new()
                .name("boomerang-search".into())
                .spawn(move || linux::search(states));
        }
        boomerangs
    }
}

/// The start of a receiver's name in the controller list.
const PREFIX: &str = "Real Boomerang ";

impl RealBoomerangs {
    /// The name the `index`-th receiver appears under in the controller list.
    pub fn name(index: usize) -> String {
        format!("{PREFIX}{}", index + 1)
    }

    /// The index of a name given by [`RealBoomerangs::name`].
    pub fn index_of_name(name: &str) -> Option<usize> {
        name.strip_prefix(PREFIX)?
            .parse::<usize>()
            .ok()?
            .checked_sub(1)
    }

    /// How many receivers were found (including nodes in `permission_denied`).
    pub fn count(&self) -> usize {
        self.states.lock().map(|e| e.len()).unwrap_or(0)
    }

    /// State of the `index`-th receiver.
    pub fn state(&self, index: usize) -> Option<RealBoomerangState> {
        self.states
            .lock()
            .ok()?
            .get(index)
            .map(|(_, state)| state.clone())
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::collections::HashSet;
    use std::fs::{File, OpenOptions};
    use std::io::{ErrorKind, Read, Write};
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    /// Looks for receivers forever, opening a reader for each new hidraw node.
    pub(super) fn search(states: Arc<Mutex<Vec<(PathBuf, RealBoomerangState)>>>) {
        let opened: Arc<Mutex<HashSet<PathBuf>>> = Default::default();
        loop {
            let nodes = devices();
            for node in &nodes {
                if opened.lock().is_ok_and(|a| a.contains(node)) {
                    continue;
                }
                match OpenOptions::new()
                    .read(true)
                    .write(true)
                    .custom_flags(libc::O_NONBLOCK)
                    .open(node)
                {
                    Ok(file) => {
                        if let Ok(mut list) = states.lock() {
                            list.retain(|(path, _)| path != node);
                            list.push((node.clone(), RealBoomerangState::default()));
                            list.sort_by(|a, b| node_number(&a.0).cmp(&node_number(&b.0)));
                        }
                        if let Ok(mut a) = opened.lock() {
                            a.insert(node.clone());
                        }
                        let (states, opened, node) = (states.clone(), opened.clone(), node.clone());
                        let _ =
                            std::thread::Builder::new()
                                .name("boomerang".into())
                                .spawn(move || {
                                    read(&node, file, &states);
                                    if let Ok(mut a) = opened.lock() {
                                        a.remove(&node);
                                    }
                                    if let Ok(mut list) = states.lock() {
                                        list.retain(|(path, _)| path != &node);
                                    }
                                });
                    }
                    Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                        if let Ok(mut list) = states.lock() {
                            if let Some((_, state)) = list.iter_mut().find(|(path, _)| path == node)
                            {
                                state.permission_denied = true;
                            } else {
                                list.push((
                                    node.clone(),
                                    RealBoomerangState {
                                        permission_denied: true,
                                        ..Default::default()
                                    },
                                ));
                                list.sort_by(|a, b| node_number(&a.0).cmp(&node_number(&b.0)));
                            }
                        }
                    }
                    Err(_) => {}
                }
            }
            // Forget denied nodes that disappeared, and open nodes that vanished
            // (their reader thread also removes itself when read fails).
            if let Ok(mut list) = states.lock() {
                list.retain(|(node, state)| !state.permission_denied || node.exists());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn node_number(node: &Path) -> u32 {
        node.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix("hidraw"))
            .and_then(|n| n.parse().ok())
            .unwrap_or(u32::MAX)
    }

    /// hidraw nodes whose parent HID device is the Boomerang receiver.
    fn devices() -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir("/sys/class/hidraw") else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                if !name.starts_with("hidraw") {
                    return None;
                }
                let uevent = std::fs::read_to_string(entry.path().join("device/uevent")).ok()?;
                let wanted = format!("HID_ID=0003:{VENDOR:08X}:{PRODUCT:08X}");
                if !uevent.lines().any(|line| line == wanted) {
                    return None;
                }
                Some(Path::new("/dev").join(name))
            })
            .collect();
        found.sort_by_key(|node| node_number(node));
        found
    }

    fn read(node: &Path, mut file: File, states: &Mutex<Vec<(PathBuf, RealBoomerangState)>>) {
        // Correct 8-byte write for the unnumbered output report. Without the
        // leading report ID, Linux sends SET_REPORT with report number 0x78.
        // The node is O_NONBLOCK like the capture tools: a blocking write on a
        // receiver with no OUT endpoint can wait on the control transfer.
        let mut sent = 0;
        let mut attempts = 0;
        while sent < ACTIVATION.len() {
            match file.write(&ACTIVATION[sent..]) {
                Ok(0) => return,
                Ok(count) => {
                    sent += count;
                    attempts = 0;
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
                {
                    attempts += 1;
                    if attempts >= 200 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(_) => return,
            }
        }
        let mut buffer = [0u8; 64];
        let mut filter = MotionFilter::new();
        loop {
            let count = match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error)
                    if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
                {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(_) => break,
            };
            let mut latest: Option<RealBoomerangState> = None;
            for chunk in buffer[..count].chunks_exact(REPORT_LEN) {
                if let Some(mut parsed) = parse_report(chunk) {
                    parsed.acceleration = filter.update(parsed.acceleration);
                    latest = Some(parsed);
                }
            }
            let Some(state) = latest else {
                continue;
            };
            if let Ok(mut list) = states.lock()
                && let Some((_, current)) = list.iter_mut().find(|(path, _)| path == node)
            {
                *current = RealBoomerangState {
                    permission_denied: false,
                    ..state
                };
            }
        }
    }
}

/// Renders the Boomerang texture in a true 3D perspective for the controls preview.
///
/// `address` is `boomerang3d/x/y/z`, with the accelerometer in g. The projection uses the same
/// in-plane steering angle as the 2D preview and tilts around the horizontal axis from the
/// out-of-plane component. The texture is decoded once and sampled bilinearly.
pub fn preview(address: &str) -> Option<Image> {
    let mut parts = address.split('/');
    if parts.next() != Some("boomerang3d") {
        return None;
    }
    let ax: f32 = parts.next()?.parse().ok()?;
    let ay: f32 = parts.next()?.parse().ok()?;
    let az: f32 = parts.next()?.parse().ok()?;
    let texture = boomerang_texture()?;
    Some(render_preview(texture, [ax, ay, az], 280, 260))
}

fn boomerang_texture() -> Option<&'static Image> {
    static TEXTURE: OnceLock<Option<Image>> = OnceLock::new();
    TEXTURE
        .get_or_init(|| {
            icon::decode_png(include_bytes!("../../assets/boomerang.png"))
                .ok()
                .map(|image| image.downscaled(512))
        })
        .as_ref()
}

fn render_preview(texture: &Image, acceleration: [f32; 3], width: usize, height: usize) -> Image {
    let [ax, ay, az] = acceleration;
    let magnitude = (ax * ax + ay * ay + az * az).sqrt();
    let [gx, gy, gz] = if magnitude > 1e-4 {
        [ax / magnitude, ay / magnitude, az / magnitude]
    } else {
        [0.0, 1.0, 0.0]
    };
    let in_plane = (gx * gx + gy * gy).sqrt();
    let fade = ((in_plane - 0.3) / 0.4).clamp(0.0, 1.0);
    // Same steering direction as the 2D view: a right turn rotates clockwise on screen.
    let theta = (-gx.atan2(gy)) * fade;
    let phi = (-gz.atan2(in_plane)).clamp(-1.25, 1.25);
    let (sin_t, cos_t) = theta.sin_cos();
    let (sin_p, cos_p) = phi.sin_cos();
    // Plane normal after R = Rz(theta) * Rx(phi).
    let normal = [sin_p * sin_t, -sin_p * cos_t, cos_p];

    let model_width = 1.0_f32;
    let model_height = texture.height as f32 / texture.width as f32;
    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;
    let distance = 4.0_f32;
    let half_diagonal =
        (0.25 * model_width * model_width + 0.25 * model_height * model_height).sqrt();
    let pixels_per_unit = 0.84 * (width.min(height) as f32 / 2.0) / half_diagonal;
    let focal = pixels_per_unit * distance;

    let mut rgba = vec![0u8; width * height * 4];
    for py in 0..height {
        for px in 0..width {
            let nx = (px as f32 + 0.5 - center_x) / focal;
            let ny = (py as f32 + 0.5 - center_y) / focal;
            let denominator = normal[0] * nx + normal[1] * ny - normal[2];
            if denominator.abs() < 1e-6 {
                continue;
            }
            let t = -(normal[2] * distance) / denominator;
            if t <= 0.0 {
                continue;
            }
            let point = [t * nx, t * ny, distance - t];
            // R^T * point = Rx(-phi) * Rz(-theta) * point.
            let x1 = cos_t * point[0] + sin_t * point[1];
            let y1 = -sin_t * point[0] + cos_t * point[1];
            let z1 = point[2];
            let x2 = x1;
            let y2 = cos_p * y1 + sin_p * z1;
            let u = x2 / model_width + 0.5;
            let v = y2 / model_height + 0.5;
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let pixel = sample_bilinear(texture, u, v);
            let at = (py * width + px) * 4;
            rgba[at..at + 4].copy_from_slice(&pixel);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

fn sample_bilinear(texture: &Image, u: f32, v: f32) -> [u8; 4] {
    let x = u * texture.width as f32 - 0.5;
    let y = v * texture.height as f32 - 0.5;
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let mut sum = [0.0_f32; 4];
    let mut weights = 0.0_f32;
    for (dy, wy) in [(0.0, 1.0 - fy), (1.0, fy)] {
        for (dx, wx) in [(0.0, 1.0 - fx), (1.0, fx)] {
            let xi = (x0 + dx).clamp(0.0, texture.width as f32 - 1.0) as usize;
            let yi = (y0 + dy).clamp(0.0, texture.height as f32 - 1.0) as usize;
            let at = (yi * texture.width + xi) * 4;
            let weight = wx * wy;
            let alpha = texture.rgba[at + 3] as f32 / 255.0;
            for channel in 0..3 {
                sum[channel] += texture.rgba[at + channel] as f32 * alpha * weight;
            }
            sum[3] += alpha * weight;
            weights += weight;
        }
    }
    if sum[3] <= 1e-5 || weights <= 0.0 {
        return [0, 0, 0, 0];
    }
    let alpha = (sum[3] / weights).clamp(0.0, 1.0);
    let color = |channel: usize| (sum[channel] / sum[3]).clamp(0.0, 255.0) as u8;
    [color(0), color(1), color(2), (alpha * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(x: u8, y: u8, z: u8, b8: u8, b9: u8) -> [u8; 10] {
        [x, y, z, 0xff, 0x0b, 0x07, 0xbe, 0x00, b8, b9]
    }

    #[test]
    fn activation_report_matches_the_console_command() {
        assert_eq!(
            &ACTIVATION[1..],
            &[0x00, 0x78, 0x00, 0x03, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn parses_axes_from_the_measured_orientation() {
        let table = parse_report(&report(127, 131, 174, 0, 0)).unwrap();
        assert!((table.acceleration[0] - (-1.0 / 45.3)).abs() < 1e-4);
        assert!((table.acceleration[1] - (3.0 / 45.3)).abs() < 1e-4);
        assert!((table.acceleration[2] - (46.0 / 45.3)).abs() < 1e-4);
        let magnitude = (table.acceleration[0].powi(2)
            + table.acceleration[1].powi(2)
            + table.acceleration[2].powi(2))
        .sqrt();
        assert!(
            (magnitude - 1.0).abs() < 0.03,
            "measured gravity: {magnitude}"
        );
        assert!(table.with_accelerometer);
        assert!(!table.permission_denied);
    }

    #[test]
    fn the_motion_filter_ignores_jitter_and_follows_a_tilt() {
        let mut filter = MotionFilter::new();
        assert_eq!(filter.update([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
        for i in 0..20 {
            let jitter = if i % 2 == 0 { 0.015 } else { -0.015 };
            assert_eq!(filter.update([jitter, jitter, 1.0]), [0.0, 0.0, 1.0]);
        }
        for _ in 0..20 {
            let _ = filter.update([0.7, 0.0, 0.7]);
        }
        let [x, _, z] = filter.update([0.7, 0.0, 0.7]);
        assert!(x > 0.6 && z < 0.8, "tilt was not followed: {x} {z}");
    }

    #[test]
    fn parses_measured_buttons_and_hat() {
        let left_with_button_1 = parse_report(&report(166, 145, 137, 0x10, 0x00)).unwrap();
        assert!(left_with_button_1.pressed("1"));
        assert!(!left_with_button_1.pressed("2"));
        assert_eq!(left_with_button_1.pressed_names(), vec!["1"]);

        let right = parse_report(&report(81, 115, 141, 0x20, 0x00)).unwrap();
        assert!(right.pressed("2"));
        assert_eq!(right.pressed_names(), vec!["2"]);

        let home = parse_report(&report(128, 121, 173, 0x00, 0x20)).unwrap();
        assert!(home.pressed("home"));
        assert_eq!(home.pressed_names(), vec!["home"]);

        let hat_right = parse_report(&report(127, 131, 174, 0x03, 0x00)).unwrap();
        assert_eq!(hat_right.hat, 3);
        assert!(hat_right.pressed("right"));
        assert!(!hat_right.pressed("left"));

        let hat_diagonal = parse_report(&report(127, 131, 174, 0x02, 0x00)).unwrap();
        assert!(hat_diagonal.pressed("up"));
        assert!(hat_diagonal.pressed("right"));
    }

    #[test]
    fn the_preview_renders_the_texture() {
        let image = preview("boomerang3d/-0.70/0.52/0.63").unwrap();
        assert_eq!((image.width, image.height), (280, 260));
        assert!(image.rgba.chunks_exact(4).any(|pixel| pixel[3] > 0));
        if let Some(path) = std::env::var_os("ZEEBX_PREVIEW_OUT") {
            let mut ppm = format!("P6\n{} {}\n255\n", image.width, image.height).into_bytes();
            for pixel in image.rgba.chunks_exact(4) {
                let alpha = pixel[3] as u32;
                for (channel, background) in [32u32, 48, 64].into_iter().enumerate() {
                    let value =
                        (background * (255 - alpha) + pixel[channel] as u32 * alpha) / 255;
                    ppm.push(value as u8);
                }
            }
            std::fs::write(path, ppm).unwrap();
        }
    }

    #[test]
    fn ignores_truncated_reports() {
        assert!(parse_report(&[0u8; REPORT_LEN - 1]).is_none());
    }
}
