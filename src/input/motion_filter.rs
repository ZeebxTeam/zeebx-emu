//! The motion filter shared by every Boomerang sensor source.
//!
//! The real Boomerang receiver, the Linux `/dev/input` sensors and the Wii Remote all report at a
//! different rate, and a held controller still jitters. The filter applies the same low-pass and
//! output hysteresis so report jitter does not look like motion while the controller is held still
//! for calibration, without adding noticeable lag when the controller is actually tilted.
//!
//! **Feed it once per report, not once per axis.** A sensor often sends only the axis that
//! changed; applying the low-pass once per axis event smooths the same sample several times per
//! report and adds lag.

/// Low-pass and hysteresis on the accelerometer.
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

#[cfg(target_os = "linux")]
mod linux {
    use std::os::fd::AsRawFd;

    /// The default units per g when a driver does not fill in `resolution`.
    pub const UNITS_PER_G_WITHOUT_RESOLUTION: f32 = 100.0;

    /// `EVIOCGABS(axis)`: `_IOR('E', 0x40 + axis, struct input_absinfo)`, 24 bytes.
    const REQUEST_MASK: u64 = 0x8000_0000u64 | (24 << 16) | ((b'E' as u64) << 8);

    /// The current value of one axis, in the driver's units, without waiting for an event.
    ///
    /// `input_absinfo` is six `i32`s: value, minimum, maximum, fuzz, flat, resolution.
    pub fn abs_value(file: &std::fs::File, axis: u16) -> Option<f32> {
        let mut info = [0i32; 6];
        // SAFETY: the `ioctl` writes exactly the 24 bytes of `input_absinfo` into `info`.
        let result =
            unsafe { libc::ioctl(file.as_raw_fd(), (REQUEST_MASK | u64::from(0x40 + axis)) as _, info.as_mut_ptr()) };
        (result == 0).then_some(info[0] as f32)
    }

    /// The units per g an axis declares, or the fallback when the driver leaves it zero.
    pub fn units_per_g(file: &std::fs::File, axis: u16) -> f32 {
        let mut info = [0i32; 6];
        // SAFETY: the `ioctl` writes exactly the 24 bytes of `input_absinfo` into `info`.
        let result =
            unsafe { libc::ioctl(file.as_raw_fd(), (REQUEST_MASK | u64::from(0x40 + axis)) as _, info.as_mut_ptr()) };
        match (result, info[5]) {
            (0, resolution) if resolution > 0 => resolution as f32,
            _ => UNITS_PER_G_WITHOUT_RESOLUTION,
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{abs_value, units_per_g, UNITS_PER_G_WITHOUT_RESOLUTION};

#[cfg(test)]
mod tests {
    use super::*;

    /// The motion filter ignores jitter and follows a tilt.
    #[test]
    fn the_motion_filter_ignores_jitter_and_follows_a_tilt() {
        let mut filter = MotionFilter::new();
        assert_eq!(filter.update([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
        for jitter in [0.01, -0.01] {
            assert_eq!(filter.update([jitter, jitter, 1.0]), [0.0, 0.0, 1.0]);
        }
        for _ in 0..10 {
            let _ = filter.update([0.7, 0.0, 0.7]);
        }
        let [x, _, z] = filter.update([0.7, 0.0, 0.7]);
        assert!(x > 0.5 && x < 1.0, "x = {x}");
        assert!(z > 0.5 && z < 1.0, "z = {z}");
    }

    /// A partial report keeps the axes it did not send, and one report is one filter update.
    #[test]
    fn one_report_is_one_update() {
        let mut filter = MotionFilter::new();
        assert_eq!(filter.update([0.1, 0.0, 1.0]), [0.1, 0.0, 1.0]);
        // A new report with only Y changed: X and Z stay, Y follows the low-pass.
        let [x, y, z] = filter.update([0.1, 0.7, 1.0]);
        assert!((x - 0.1).abs() < 1e-6, "x = {x}");
        assert!(y > 0.2 && y < 0.7, "y = {y}");
        assert!((z - 1.0).abs() < 1e-6, "z = {z}");
    }

    /// A reconnect creates a new filter: the old held state is not blended into the first
    /// reading of the new session.
    #[test]
    fn a_reconnect_starts_from_the_first_reading() {
        let mut filter = MotionFilter::new();
        for _ in 0..10 {
            let _ = filter.update([0.8, 0.0, 0.6]);
        }
        let mut filter = MotionFilter::new();
        assert_eq!(
            filter.update([0.0, 0.0, 1.0]),
            [0.0, 0.0, 1.0],
            "a new filter trusts its first sample"
        );
    }
}
