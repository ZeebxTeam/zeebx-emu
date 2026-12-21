//! Per-game pacing patches, applied to the module bytes before the image is parsed.
//!
//! The model is PCSX2's GameDB: every entry names the game (by its applet class), the bytes it
//! expects at a file offset and the bytes that go in their place, and the emulator patches the
//! copy in memory while loading — the player's file never changes. Only what was measured and
//! decoded belongs here: a patch without a measurement is a guess with an address.
//!
//! The first entry is Resident Evil 4's frame regulator (the patch from modder Jailson, decoded
//! in issue #81): the game computes `wait = budget − elapsed` and then clamps `wait = max(wait,
//! 10)` before waiting — on a machine already over budget, that is an extra 10 ms per slow frame.
//! With 1, the over-budget frame waits 1 ms. The rest of the modder's package (offset and
//! timestamp) stays out: the offset was not fully decoded, and the timestamp is package metadata,
//! not behaviour.

/// One patch: where in the `.mod` file, what must be there, and what replaces it.
///
/// **File** offsets, not guest addresses: the patch happens on the bytes read, before parsing —
/// there is no load-address arithmetic involved.
struct Patch {
    offset: usize,
    expected: &'static [u8],
    replacement: &'static [u8],
}

/// A patched game: the class, the name for the log and the reason on record.
struct Game {
    class: u32,
    name: &'static str,
    reason: &'static str,
    patches: &'static [Patch],
}

/// The whole database. One entry per game, each with its measured reason.
static GAMES: &[Game] = &[Game {
    // The BREW class of the applet (the one `applet_clsid` returns), not the package folder
    // number: Resident Evil 4 lives in `mod/276675`, and presents itself as 0x0108af6c.
    class: 0x0108af6c,
    name: "Resident Evil 4",
    reason: "frame regulator's minimum wait from 10 ms to 1 ms (issue #81)",
    patches: &[
        // File offsets (the disassembly's `cmp` counts from 1): the two `0x0a` of the
        // regulator.
        Patch {
            offset: 179136,
            expected: &[0x0a],
            replacement: &[0x01],
        },
        Patch {
            offset: 179144,
            expected: &[0x0a],
            replacement: &[0x01],
        },
    ],
}];

/// Applies the game's patches to the module bytes, returning the patched bytes.
///
/// **All or nothing per game**: if any expected byte does not match (another version of the
/// module, for example), **no** patch of that game goes in — half a patch is the worst of both
/// worlds, because the game would run like neither the original nor the patched one. What did not
/// match is logged, and the game goes on unpatched.
///
/// `enabled` is the caller's switch: the ROM scan measures the intact module and passes `false`
/// (see [`crate::scan`]). `ZEEBX_PATCH=0` turns everything off regardless of the caller — the
/// emergency switch for a patch that misbehaves on an untested version, following the same
/// convention as the other `ZEEBX_*` switches.
pub fn apply_for(class: Option<u32>, mut bytes: Vec<u8>, enabled: bool) -> Vec<u8> {
    if !enabled || env_disabled() {
        crate::logging!(
            crate::logging::Level::Debug,
            "patch",
            "patches disabled (caller or ZEEBX_PATCH=0)"
        );
        return bytes;
    }
    let Some(class) = class else {
        return bytes;
    };
    let Some(game) = GAMES.iter().find(|g| g.class == class) else {
        return bytes;
    };
    let matches = game.patches.iter().all(|p| {
        bytes
            .get(p.offset..p.offset + p.expected.len())
            .is_some_and(|slice| slice == p.expected)
    });
    if !matches {
        crate::logging!(
            crate::logging::Level::Warning,
            "patch",
            "{}: bytes differ from the expected ones, patch not applied ({})",
            game.name,
            game.reason,
        );
        return bytes;
    }
    for p in game.patches {
        // Expected and replacement have to be the same length: the table is static and reviewed,
        // and this `debug_assert` is the net against a typo that would write past the checked
        // region.
        debug_assert_eq!(p.expected.len(), p.replacement.len());
        bytes[p.offset..p.offset + p.replacement.len()].copy_from_slice(p.replacement);
    }
    crate::logging!(
        crate::logging::Level::Info,
        "patch",
        "{}: {} patch(es) applied ({})",
        game.name,
        game.patches.len(),
        game.reason,
    );
    bytes
}

/// Whether the environment turns the patches off. `ZEEBX_PATCH=0` is the documented switch.
fn env_disabled() -> bool {
    matches!(crate::config::env_var("ZEEBX_PATCH").as_deref(), Ok("0"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Resident Evil 4's original bytes at the two regulator points, and nothing else.
    fn re4_module() -> Vec<u8> {
        let mut bytes = vec![0u8; 180000];
        bytes[179136] = 0x0a;
        bytes[179144] = 0x0a;
        bytes
    }

    #[test]
    fn the_re4_patch_turns_both_tens_into_ones() {
        let patched = apply_for(Some(0x0108af6c), re4_module(), true);
        assert_eq!(patched[179136], 0x01);
        assert_eq!(patched[179144], 0x01);
    }

    #[test]
    fn mismatched_bytes_cancel_the_whole_game() {
        let mut bytes = re4_module();
        bytes[179144] = 0x05;
        let output = apply_for(Some(0x0108af6c), bytes.clone(), true);
        assert_eq!(
            output, bytes,
            "one expected byte off must not apply the other patch"
        );
    }

    #[test]
    fn unknown_class_passes_through() {
        let bytes = re4_module();
        let output = apply_for(Some(1), bytes.clone(), true);
        assert_eq!(output, bytes);
    }

    #[test]
    fn missing_class_passes_through() {
        let bytes = re4_module();
        let output = apply_for(None, bytes.clone(), true);
        assert_eq!(output, bytes);
    }

    #[test]
    fn disabled_passes_through() {
        let bytes = re4_module();
        let output = apply_for(Some(0x0108af6c), bytes.clone(), false);
        assert_eq!(output, bytes, "with the switch off nothing goes in");
    }
}
