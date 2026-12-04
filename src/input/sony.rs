//! Sony controllers (DualSense, DUALSHOCK 4) read straight from HID, on Windows.
//!
//! **Windows.Gaming.Input does not list them.** It is what `gilrs` reads on Windows, and with a
//! DualSense paired over Bluetooth it returned only the other (XInput) pad — measured on
//! 2026-11-29 with a probe calling `RawGameController::RawGameControllers` directly, `gilrs` out
//! of the way. Windows itself sees the pad, as a "HID-compliant game controller", and a plain
//! process can open it and read its reports: the same probe read report `0x01` every few
//! milliseconds, with Steam open. So the reports are read here, and the pads join the list
//! `Gamepads` gives, under the button and axis names the settings file stores.
//!
//! On Linux the kernel's `hid-playstation` makes them ordinary evdev pads, and `gilrs` reads them;
//! this module is only compiled into the reader on Windows. The report parsing is plain Rust and
//! tested everywhere.

use gilrs::{Axis, Button};

use super::gamepads::Battery;

/// Sony's USB vendor ID.
pub const VENDOR: u16 = 0x054c;

/// The pads read here: product ID, name, and whether it speaks the DualSense's report layout.
pub const PRODUCTS: [(u16, &str, bool); 6] = [
    (0x0ce6, "DualSense Wireless Controller", true),
    (0x0df2, "DualSense Edge Wireless Controller", true),
    (0x05c4, "DUALSHOCK 4 Wireless Controller", false),
    (0x09cc, "DUALSHOCK 4 Wireless Controller", false),
    (0x0ba0, "DUALSHOCK 4 USB Wireless Adaptor", false),
    (0x0da7, "DUALSHOCK 4 Wireless Controller", false),
];

/// What a pad has pressed and where its sticks are.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    buttons: u32,
    /// Left X, left Y, right X, right Y, from -1 to 1, Y up (as `gilrs` gives them).
    axes: [f32; 4],
    /// Only the full reports carry it: over Bluetooth's simple mode it stays unknown.
    pub battery: Battery,
}

/// The order of the bits in [`State::buttons`].
const BUTTON_BITS: [Button; 17] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::RightTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger2,
    Button::Select,
    Button::Start,
    Button::Mode,
    Button::LeftThumb,
    Button::RightThumb,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

impl State {
    pub fn is_pressed(&self, button: Button) -> bool {
        BUTTON_BITS
            .iter()
            .position(|&b| b == button)
            .is_some_and(|bit| self.buttons & (1 << bit) != 0)
    }

    pub fn value(&self, axis: Axis) -> f32 {
        match axis {
            Axis::LeftStickX => self.axes[0],
            Axis::LeftStickY => self.axes[1],
            Axis::RightStickX => self.axes[2],
            Axis::RightStickY => self.axes[3],
            _ => 0.0,
        }
    }

    fn press(&mut self, button: Button, down: bool) {
        if let Some(bit) = BUTTON_BITS.iter().position(|&b| b == button)
            && down
        {
            self.buttons |= 1 << bit;
        }
    }

    /// Whether someone did something between `self` and `other`: a button changed, or a stick
    /// crossed half its travel. Stick noise around the centre is not "someone".
    pub fn input_since(&self, other: &State) -> bool {
        let pushed = |s: &State| s.axes.map(|a| a.abs() >= 0.5);
        (self.buttons != other.buttons && self.buttons & !other.buttons != 0) || pushed(self) != pushed(other)
    }
}

/// A stick byte (0 at the left or top, 255 at the right or bottom) as -1..1.
fn stick(byte: u8, flip: bool) -> f32 {
    let value = ((f32::from(byte) - 128.0) / 127.0).clamp(-1.0, 1.0);
    if flip { -value } else { value }
}

/// Reads an input report. `bluetooth` says how the pad is connected, and `dualsense` which pad it
/// is: report `0x01` means different layouts for the two.
///
/// - DualSense over USB (`0x01`) and over Bluetooth in its full mode (`0x31`): sticks, then the
///   analog triggers, a counter, and three bytes of buttons.
/// - Over Bluetooth before anyone switches it to the full mode — which is how it arrives when
///   nothing (Steam, a game) has talked to it — the DualSense sends `0x01` in the DUALSHOCK 4's
///   layout: sticks, three bytes of buttons, then the triggers. The DUALSHOCK 4 uses that layout
///   over USB (`0x01`) and, three bytes in, over Bluetooth (`0x11`).
pub fn parse(report: &[u8], bluetooth: bool, dualsense: bool) -> Option<State> {
    let (offset, ds5) = match report.first()? {
        0x01 if dualsense && !bluetooth => (1, true),
        0x01 => (1, false),
        0x31 => (2, true),
        0x11 => (3, false),
        _ => return None,
    };
    let data = report.get(offset..offset + 10)?;
    let (b0, b1, b2) = if ds5 { (data[7], data[8], data[9]) } else { (data[4], data[5], data[6]) };
    // The simple Bluetooth report (`0x01` over Bluetooth) ends at the triggers: no battery.
    let full = !(report[0] == 0x01 && bluetooth);
    let battery = match (full, ds5) {
        (false, _) => Battery::Unknown,
        (true, true) => report.get(offset + 52).map_or(Battery::Unknown, |&s| dualsense_battery(s)),
        (true, false) => report.get(offset + 29).map_or(Battery::Unknown, |&s| dualshock4_battery(s)),
    };
    let mut state = State {
        buttons: 0,
        axes: [stick(data[0], false), stick(data[1], true), stick(data[2], false), stick(data[3], true)],
        battery,
    };
    state.press(Button::West, b0 & 0x10 != 0);
    state.press(Button::South, b0 & 0x20 != 0);
    state.press(Button::East, b0 & 0x40 != 0);
    state.press(Button::North, b0 & 0x80 != 0);
    // The d-pad is a hat: 0 up, clockwise to 7, 8 (or more) at rest.
    let hat = b0 & 0x0f;
    state.press(Button::DPadUp, matches!(hat, 7 | 0 | 1));
    state.press(Button::DPadRight, matches!(hat, 1..=3));
    state.press(Button::DPadDown, matches!(hat, 3..=5));
    state.press(Button::DPadLeft, matches!(hat, 5..=7));
    state.press(Button::LeftTrigger, b1 & 0x01 != 0);
    state.press(Button::RightTrigger, b1 & 0x02 != 0);
    state.press(Button::LeftTrigger2, b1 & 0x04 != 0);
    state.press(Button::RightTrigger2, b1 & 0x08 != 0);
    state.press(Button::Select, b1 & 0x10 != 0);
    state.press(Button::Start, b1 & 0x20 != 0);
    state.press(Button::LeftThumb, b1 & 0x40 != 0);
    state.press(Button::RightThumb, b1 & 0x80 != 0);
    state.press(Button::Mode, b2 & 0x01 != 0);
    Some(state)
}

/// The DualSense's status byte: the level in tenths in the low nibble, the charge state in the
/// high one — as Linux's `hid-playstation` reads it, including its +5 so that "0" is not empty.
fn dualsense_battery(status: u8) -> Battery {
    let level = ((status & 0x0f) * 10 + 5).min(100);
    match status >> 4 {
        0x0 => Battery::Discharging(level),
        0x1 => Battery::Charging(level),
        0x2 => Battery::Full,
        _ => Battery::Unknown,
    }
}

/// The DUALSHOCK 4's first status byte: the level in the low nibble, and a cable bit (`0x10`).
/// On the cable the level runs to 11, where 10 is full and 11 an error (`hid-playstation`).
fn dualshock4_battery(status: u8) -> Battery {
    let level = status & 0x0f;
    if status & 0x10 != 0 {
        match level {
            0..=9 => Battery::Charging(level * 10 + 5),
            10 => Battery::Full,
            _ => Battery::Unknown,
        }
    } else {
        Battery::Discharging((level.min(10) * 10 + 5).min(100))
    }
}

/// The light bar's color when the emulator stops choosing it: the blue the pads show as player 1
/// (`hid-playstation`'s first player color), so turning the option off leaves the pad looking
/// as it does anywhere else, not frozen on the last theme.
pub const DEFAULT_LIGHT: [u8; 3] = [0x00, 0x00, 0x40];

/// An output report that sets the light bar, in the shape the pad and the link ask for — the
/// layouts of Linux's `hid-playstation` and SDL's HIDAPI drivers.
///
/// `color` `None` is the DualSense's light-bar setup: the "fade out" that releases the bar from
/// the firmware's own startup animation. Both drivers send it once, on its own, before the first
/// color; the DUALSHOCK 4 has nothing of the kind, and gets no report for it.
///
/// `sequence` is the Bluetooth DualSense's 4-bit counter. Over Bluetooth every report ends in a
/// CRC-32 of the HID header byte (`0xa2`) and the report itself: one that does not match is
/// dropped by the pad without a word.
pub fn light_report(color: Option<[u8; 3]>, bluetooth: bool, dualsense: bool, sequence: u8) -> Option<Vec<u8>> {
    if dualsense {
        // `dualsense_output_report_common`: 47 bytes.
        let mut common = [0u8; 47];
        match color {
            Some([r, g, b]) => {
                common[1] = 0x04; // valid_flag1: LIGHTBAR_CONTROL_ENABLE
                common[44..47].copy_from_slice(&[r, g, b]);
            }
            None => {
                common[38] = 0x02; // valid_flag2: LIGHTBAR_SETUP_CONTROL_ENABLE
                common[41] = 0x02; // lightbar_setup: LIGHT_OUT
            }
        }
        let report = if bluetooth {
            let mut report = vec![0u8; 78];
            report[0] = 0x31;
            report[1] = (sequence & 0x0f) << 4;
            report[2] = 0x10; // DS_OUTPUT_TAG
            report[3..50].copy_from_slice(&common);
            sign(&mut report);
            report
        } else {
            let mut report = vec![0x02];
            report.extend_from_slice(&common);
            report
        };
        return Some(report);
    }
    let [r, g, b] = color?;
    // `dualshock4_output_report_common`: valid_flag0, valid_flag1, reserved, the two motors, the
    // color, the flash times. Only the light bar is marked valid: a rumble left at zero here would
    // otherwise stop one a game asked for.
    let common = [0x02, 0x00, 0x00, 0x00, 0x00, r, g, b, 0x00, 0x00];
    Some(if bluetooth {
        let mut report = vec![0u8; 78];
        report[0] = 0x11;
        // HID + CRC32, and the 4 ms report interval the pad uses by default.
        report[1] = 0xc0 | 0x04;
        report[3..13].copy_from_slice(&common);
        sign(&mut report);
        report
    } else {
        let mut report = vec![0u8; 32];
        report[0] = 0x05;
        report[1..11].copy_from_slice(&common);
        report
    })
}

/// Writes the Bluetooth CRC-32 into the report's last four bytes, little-endian.
fn sign(report: &mut [u8]) {
    let end = report.len() - 4;
    let crc = crc32(std::iter::once(0xa2).chain(report[..end].iter().copied()));
    report[end..].copy_from_slice(&crc.to_le_bytes());
}

/// The CRC-32 of zlib and Ethernet (reflected `0xedb88320`). Four bytes a report, a few reports a
/// minute: a table would be bigger than the work it saves.
fn crc32(bytes: impl IntoIterator<Item = u8>) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A Sony pad found over HID, as the last report left it.
#[derive(Debug, Clone)]
pub struct SonyPad {
    pub path: String,
    pub name: &'static str,
    pub product: u16,
    /// Connected over Bluetooth rather than the cable: the reports change shape.
    pub bluetooth: bool,
    /// Speaks the DualSense's layout (DualSense, DualSense Edge) rather than the DUALSHOCK 4's.
    pub dualsense: bool,
    pub state: State,
    /// When someone last pressed or pushed something on it.
    pub last_input: Option<std::time::Instant>,
}

#[cfg(windows)]
pub use reader::Reader;

#[cfg(windows)]
mod reader {
    use std::collections::HashSet;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
        SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HIDD_ATTRIBUTES, HIDP_CAPS, HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature,
        HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    };
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile,
    };

    use super::{DEFAULT_LIGHT, PRODUCTS, SonyPad, VENDOR, light_report, parse};

    /// How often the HID devices are listed again, to find a pad connected later.
    const SCAN_EVERY: Duration = Duration::from_secs(2);

    /// The Sony pads connected, kept current by threads of their own: one that lists the HID
    /// devices every two seconds, and one per pad blocked on its reports.
    pub struct Reader {
        pads: Arc<Mutex<Vec<SonyPad>>>,
        light: Arc<Mutex<Light>>,
    }

    /// The light bar the frontend asked for, and what it takes to get it there.
    #[derive(Default)]
    struct Light {
        /// `None`: the emulator does not choose the color, and leaves the pads alone.
        color: Option<[u8; 3]>,
        /// The Bluetooth DualSense's output counter, shared by every pad: it only has to change
        /// from one report to the next.
        sequence: u8,
        /// The DualSenses that already got the light-bar setup since they connected.
        set_up: HashSet<String>,
    }

    impl Reader {
        pub fn new() -> Reader {
            let pads: Arc<Mutex<Vec<SonyPad>>> = Arc::new(Mutex::new(Vec::new()));
            let light: Arc<Mutex<Light>> = Arc::default();
            let shared = pads.clone();
            let shared_light = light.clone();
            let spawned = std::thread::Builder::new()
                .name("sony-hid-scan".into())
                .spawn(move || loop {
                    for (path, product, name, dualsense) in list() {
                        let known = shared.lock().is_ok_and(|p| p.iter().any(|pad| pad.path == path));
                        if !known {
                            open(&shared, &shared_light, path, product, name, dualsense);
                        }
                    }
                    std::thread::sleep(SCAN_EVERY);
                });
            if let Err(error) = spawned {
                crate::logging!(crate::logging::Level::Warning, "controles", "Sony HID scan: {error}");
            }
            Reader { pads, light }
        }

        /// The pads as their last reports left them.
        pub fn pads(&self) -> Vec<SonyPad> {
            self.pads.lock().map(|p| p.clone()).unwrap_or_default()
        }

        /// Paints every connected pad's light bar, and every pad that connects later. `None`
        /// hands the bar back: the pads go to [`DEFAULT_LIGHT`] once, and are left alone after.
        ///
        /// The writes go on a thread of their own: a Bluetooth pad can take its time to accept a
        /// report, and this is called from the interface's thread.
        pub fn set_light(&self, color: Option<[u8; 3]>) {
            let previous = match self.light.lock() {
                Ok(mut light) if light.color != color => std::mem::replace(&mut light.color, color),
                _ => return,
            };
            let Some(paint) = color.or(previous.map(|_| DEFAULT_LIGHT)) else {
                return;
            };
            let pads = self.pads();
            let light = self.light.clone();
            let _ = std::thread::Builder::new().name("sony-hid-light".into()).spawn(move || {
                for pad in pads {
                    paint_light(&light, &pad.path, pad.bluetooth, pad.dualsense, paint);
                }
            });
        }
    }

    /// Sends `color` to one pad: the DualSense's setup first, the first time since it connected.
    fn paint_light(light: &Mutex<Light>, path: &str, bluetooth: bool, dualsense: bool, color: [u8; 3]) {
        let Some(handle) = open_handle(path) else {
            return;
        };
        let length = output_length(handle);
        let set_up = dualsense && light.lock().is_ok_and(|mut l| l.set_up.insert(path.to_string()));
        let sequence = || {
            light.lock().map_or(0, |mut l| {
                let current = l.sequence;
                l.sequence = (current + 1) & 0x0f;
                current
            })
        };
        let mut reports = Vec::new();
        if set_up {
            reports.extend(light_report(None, bluetooth, dualsense, sequence()));
        }
        reports.extend(light_report(Some(color), bluetooth, dualsense, sequence()));
        let sent = reports.iter().all(|report| write(handle, report, length));
        if !sent {
            crate::logging!(crate::logging::Level::Warning, "controles", "could not set the light bar of {path}");
        }
        // SAFETY: the handle opened above, used only here.
        unsafe { CloseHandle(handle) };
    }

    /// The longest output report the pad declares. Windows takes a write only at that length, so
    /// a shorter report goes padded with zeros — after its CRC, which covers only its own bytes.
    fn output_length(handle: HANDLE) -> usize {
        // SAFETY: an open HID handle; the preparsed data is freed right after reading the caps.
        unsafe {
            let mut data = 0;
            if HidD_GetPreparsedData(handle, &mut data) == 0 {
                return 0;
            }
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            HidP_GetCaps(data, &mut caps);
            HidD_FreePreparsedData(data);
            usize::from(caps.OutputReportByteLength)
        }
    }

    fn write(handle: HANDLE, report: &[u8], length: usize) -> bool {
        let mut buffer = report.to_vec();
        if buffer.len() < length {
            buffer.resize(length, 0);
        }
        let mut written = 0u32;
        // SAFETY: an open HID handle and a buffer of the length passed.
        unsafe { WriteFile(handle, buffer.as_ptr(), buffer.len() as u32, &mut written, std::ptr::null_mut()) != 0 }
    }

    /// The Sony pads among the HID devices: path, product, name, DualSense layout.
    fn list() -> Vec<(String, u16, &'static str, bool)> {
        let mut found = Vec::new();
        // SAFETY: SetupAPI over the HID interface class; every buffer is sized by the API's own
        // first call, and the list is destroyed at the end.
        unsafe {
            let mut guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut guid);
            let set = SetupDiGetClassDevsW(&guid, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if set == INVALID_HANDLE_VALUE as isize {
                return found;
            }
            for index in 0.. {
                let mut interface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                interface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut interface) == 0 {
                    break;
                }
                let mut size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(set, &interface, std::ptr::null_mut(), 0, &mut size, std::ptr::null_mut());
                // `u64`s, for the alignment the detail structure needs.
                let mut buffer = vec![0u64; (size as usize).div_ceil(8) + 1];
                let detail = buffer.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(set, &interface, detail, size, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                    continue;
                }
                let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
                let mut length = 0;
                while *start.add(length) != 0 {
                    length += 1;
                }
                let path = String::from_utf16_lossy(std::slice::from_raw_parts(start, length));
                // The path carries the IDs (`vid_054c&pid_0ce6`, or `vid&0002054c_pid&0ce6` over
                // Bluetooth): no need to open what is not Sony's.
                let lower = path.to_ascii_lowercase();
                if !lower.contains("054c") {
                    continue;
                }
                if let Some(&(product, name, dualsense)) =
                    PRODUCTS.iter().find(|(pid, ..)| lower.contains(&format!("pid&{pid:04x}")) || lower.contains(&format!("pid_{pid:04x}")))
                {
                    found.push((path, product, name, dualsense));
                }
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        found
    }

    fn open_handle(path: &str) -> Option<HANDLE> {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: a NUL-terminated path; shared read and write, so Steam and the system keep
        // their own access to the pad.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        (handle != INVALID_HANDLE_VALUE).then_some(handle)
    }

    /// Opens the pad, adds it to the list and starts its reading thread. A pad that does not
    /// open is left for the next scan.
    fn open(
        pads: &Arc<Mutex<Vec<SonyPad>>>,
        light: &Arc<Mutex<Light>>,
        path: String,
        product: u16,
        name: &'static str,
        dualsense: bool,
    ) {
        let Some(handle) = open_handle(&path) else {
            return;
        };
        // SAFETY: an open HID handle and a sized attributes structure.
        let vendor = unsafe {
            let mut attributes: HIDD_ATTRIBUTES = std::mem::zeroed();
            attributes.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
            HidD_GetAttributes(handle, &mut attributes);
            attributes.VendorID
        };
        if vendor != VENDOR {
            // SAFETY: the handle opened above.
            unsafe { CloseHandle(handle) };
            return;
        }
        let bluetooth = path.contains("00001124-0000-1000-8000-00805f9b34fb");
        if bluetooth {
            // Over Bluetooth the pad starts in a simple mode, whose report has no battery. Reading
            // the calibration feature report (`0x05`) switches it to the full one (`0x31` on the
            // DualSense) — what SDL and Linux do. Measured on a DualSense on 2026-11-29: three
            // simple reports, then only full ones. A pad that refuses stays simple, and the
            // battery unknown.
            let mut feature = [0u8; 64];
            feature[0] = 0x05;
            // SAFETY: an open HID handle and a buffer larger than the report asked for.
            unsafe { HidD_GetFeature(handle, feature.as_mut_ptr().cast(), 41) };
        }
        crate::logging!(
            crate::logging::Level::Info,
            "controles",
            "connected over HID: {name} [054c:{product:04x}]{}",
            if bluetooth { " via Bluetooth" } else { "" }
        );
        if let Ok(mut list) = pads.lock() {
            list.push(SonyPad {
                path: path.clone(),
                name,
                product,
                bluetooth,
                dualsense,
                state: Default::default(),
                last_input: None,
            });
        }
        // A pad that connects after the color was chosen gets it too.
        if let Some(color) = light.lock().ok().and_then(|l| l.color) {
            paint_light(light, &path, bluetooth, dualsense, color);
        }
        let light = light.clone();
        let pads = pads.clone();
        // The handle crosses into the thread as a number: it is the thread's alone from here.
        let raw = handle as usize;
        let spawned = std::thread::Builder::new().name("sony-hid".into()).spawn(move || {
            let handle = raw as HANDLE;
            let mut report = [0u8; 128];
            loop {
                let mut read = 0u32;
                // SAFETY: a blocking read into a buffer larger than any of these reports.
                let ok = unsafe {
                    ReadFile(handle, report.as_mut_ptr(), report.len() as u32, &mut read, std::ptr::null_mut())
                };
                if ok == 0 {
                    break;
                }
                let Some(state) = parse(&report[..read as usize], bluetooth, dualsense) else {
                    continue;
                };
                if let Ok(mut list) = pads.lock()
                    && let Some(pad) = list.iter_mut().find(|pad| pad.path == path)
                {
                    if state.input_since(&pad.state) {
                        pad.last_input = Some(Instant::now());
                    }
                    pad.state = state;
                }
            }
            // A failed read is the pad going away.
            crate::logging!(crate::logging::Level::Info, "controles", "disconnected over HID: {name}");
            if let Ok(mut list) = pads.lock() {
                list.retain(|pad| pad.path != path);
            }
            // Reconnected, it starts from the firmware's animation again and needs the setup.
            if let Ok(mut light) = light.lock() {
                light.set_up.remove(&path);
            }
            // SAFETY: the handle this thread owns.
            unsafe { CloseHandle(handle) };
        });
        if let Err(error) = spawned {
            crate::logging!(crate::logging::Level::Warning, "controles", "Sony HID reader: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the probe read from a DualSense over Bluetooth, at rest (report `0x01`, the simple
    /// layout: sticks near the centre, hat `8`, a counter in the third button byte).
    const DUALSENSE_BT_REST: [u8; 12] = [0x01, 0x86, 0x87, 0x82, 0x7b, 0x08, 0x00, 0x24, 0x00, 0x00, 0x00, 0x00];

    #[test]
    fn a_dualsense_at_rest_over_bluetooth_presses_nothing() {
        let state = parse(&DUALSENSE_BT_REST, true, true).unwrap();
        for button in BUTTON_BITS {
            assert!(!state.is_pressed(button), "{button:?}");
        }
        assert!(state.value(Axis::LeftStickX).abs() < 0.1);
        assert!(state.value(Axis::LeftStickY).abs() < 0.1);
    }

    #[test]
    fn the_simple_layout_names_the_buttons() {
        let mut report = DUALSENSE_BT_REST;
        report[5] = 0x20 | 0x02; // cross, hat right
        report[6] = 0x20 | 0x01; // options, L1
        report[7] = 0x01; // PS
        let state = parse(&report, true, true).unwrap();
        assert!(state.is_pressed(Button::South));
        assert!(state.is_pressed(Button::DPadRight));
        assert!(!state.is_pressed(Button::DPadUp));
        assert!(state.is_pressed(Button::Start));
        assert!(state.is_pressed(Button::LeftTrigger));
        assert!(state.is_pressed(Button::Mode));
    }

    #[test]
    fn the_dualsense_layout_has_the_triggers_first() {
        // USB report 0x01: sticks, L2, R2, counter, then the buttons.
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[1..5].copy_from_slice(&[0xff, 0x00, 0x80, 0x80]);
        report[8] = 0x80 | 0x08; // triangle, hat at rest
        report[9] = 0x10; // create
        let state = parse(&report, false, true).unwrap();
        assert!(state.is_pressed(Button::North));
        assert!(state.is_pressed(Button::Select));
        assert!(state.value(Axis::LeftStickX) > 0.9);
        assert!(state.value(Axis::LeftStickY) > 0.9, "top is up");
        // The same bytes over Bluetooth's full mode, one byte further.
        let mut bluetooth = [0u8; 78];
        bluetooth[0] = 0x31;
        bluetooth[2..12].copy_from_slice(&report[1..11]);
        assert_eq!(parse(&bluetooth, true, true), Some(state));
    }

    #[test]
    fn the_battery_comes_only_with_the_full_reports() {
        // What the probe read from a DualSense over Bluetooth's full mode (0x31), at rest: the
        // status byte (54) is 0x00, discharging at the lowest level.
        let full: [u8; 78] = [
            0x31, 0xf1, 0x7f, 0x79, 0x81, 0x7b, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0xe8, 0xfb,
            0xca, 0x4c, 0x04, 0x00, 0xff, 0xff, 0x05, 0x00, 0xf3, 0xfe, 0x3e, 0x1e, 0x0f, 0x06, 0x30,
            0xe1, 0x1c, 0x33, 0x0c, 0x80, 0x00, 0x00, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x09, 0x09,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x2b, 0x09, 0x1d, 0x33, 0x00, 0x00, 0x00, 0x66, 0x83, 0x0f,
            0x53, 0x51, 0xae, 0x4e, 0x5c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc4,
            0x79, 0xf1, 0x01,
        ];
        let state = parse(&full, true, true).unwrap();
        assert_eq!(state.battery, Battery::Discharging(5));
        assert!(!state.is_pressed(Button::South), "at rest");
        let mut charging = full;
        charging[54] = 0x17;
        assert_eq!(parse(&charging, true, true).unwrap().battery, Battery::Charging(75));
        charging[54] = 0x20;
        assert_eq!(parse(&charging, true, true).unwrap().battery, Battery::Full);
        // The simple mode has none.
        assert_eq!(parse(&DUALSENSE_BT_REST, true, true).unwrap().battery, Battery::Unknown);
        // The DUALSHOCK 4 over USB: status[0] at byte 30, cable bit and level.
        let mut ds4 = [0u8; 64];
        ds4[0] = 0x01;
        ds4[5] = 0x08;
        ds4[30] = 0x06;
        assert_eq!(parse(&ds4, false, false).unwrap().battery, Battery::Discharging(65));
        ds4[30] = 0x1a;
        assert_eq!(parse(&ds4, false, false).unwrap().battery, Battery::Full);
    }

    #[test]
    fn the_crc_is_zlibs() {
        assert_eq!(crc32(*b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn the_light_bar_reports_have_each_link_and_pads_shape() {
        let orange = [0xff, 0x6a, 0x2b];
        // DualSense over USB: 0x02, then the common block, the color at its end.
        let usb = light_report(Some(orange), false, true, 0).unwrap();
        assert_eq!(usb.len(), 48);
        assert_eq!((usb[0], usb[2]), (0x02, 0x04));
        assert_eq!(&usb[45..48], &orange);
        // Over Bluetooth: 0x31, the counter in the high nibble, the tag, the same block three
        // bytes in, and a CRC that covers the 0xa2 header byte.
        let bt = light_report(Some(orange), true, true, 3).unwrap();
        assert_eq!(bt.len(), 78);
        assert_eq!(&bt[..3], &[0x31, 0x30, 0x10]);
        assert_eq!(&bt[47..50], &orange);
        let crc = crc32(std::iter::once(0xa2).chain(bt[..74].iter().copied()));
        assert_eq!(&bt[74..], &crc.to_le_bytes());
        // The setup touches no color.
        let setup = light_report(None, false, true, 0).unwrap();
        assert_eq!((setup[39], setup[42]), (0x02, 0x02));
        assert_eq!(&setup[45..48], &[0, 0, 0]);
        // DUALSHOCK 4: 0x05 over USB, 0x11 with HID + CRC over Bluetooth; no setup.
        let ds4 = light_report(Some(orange), false, false, 0).unwrap();
        assert_eq!(ds4.len(), 32);
        assert_eq!((ds4[0], ds4[1]), (0x05, 0x02));
        assert_eq!(&ds4[6..9], &orange);
        let ds4_bt = light_report(Some(orange), true, false, 0).unwrap();
        assert_eq!((ds4_bt[0], ds4_bt[1], ds4_bt[3]), (0x11, 0xc4, 0x02));
        assert_eq!(&ds4_bt[8..11], &orange);
        assert_eq!(light_report(None, true, false, 0), None);
    }

    #[test]
    fn other_reports_are_ignored() {
        assert_eq!(parse(&[0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], false, true), None);
        assert_eq!(parse(&[0x01, 0x80], true, true), None);
        assert_eq!(parse(&[], true, true), None);
    }

    #[test]
    fn noise_is_not_input_but_a_press_is() {
        let rest = parse(&DUALSENSE_BT_REST, true, true).unwrap();
        let mut moved = DUALSENSE_BT_REST;
        moved[1] = 0x8a;
        assert!(!parse(&moved, true, true).unwrap().input_since(&rest));
        let mut pressed = DUALSENSE_BT_REST;
        pressed[5] = 0x28;
        assert!(parse(&pressed, true, true).unwrap().input_since(&rest));
        // Letting go is not someone picking the pad up.
        assert!(!rest.input_since(&parse(&pressed, true, true).unwrap()));
    }
}
