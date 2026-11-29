//! Telling controllers apart by USB IDs, then by name.

use crate::Family;

pub(crate) const MICROSOFT: u16 = 0x045e;
pub(crate) const SONY: u16 = 0x054c;
pub(crate) const NINTENDO: u16 = 0x057e;
pub(crate) const VALVE: u16 = 0x28de;
pub(crate) const STEAM_VIRTUAL: u16 = 0x11ff;
const STEAM_DECK: u16 = 0x1205;
const LOGITECH: u16 = 0x046d;

/// Xbox 360 pads and receivers. Everything else Microsoft makes with a d-pad is One/Series.
const XBOX_360: [u16; 5] = [0x028e, 0x028f, 0x0291, 0x02a1, 0x0719];
const PS3: [u16; 1] = [0x0268];
const PS4: [u16; 4] = [0x05c4, 0x09cc, 0x0ba0, 0x0da7];
const PS5: [u16; 2] = [0x0ce6, 0x0df2];

pub(crate) fn detect(vendor: Option<u16>, product: Option<u16>, name: &str) -> Family {
    if let Some(family) = by_ids(vendor, product) {
        // Pads that emulate a 360 through XInput (8BitDo, and many clones) report Microsoft's
        // vendor with a product of their own; their name still says "360".
        if family == Family::XboxOne && by_name(name) == Some(Family::Xbox360) {
            return Family::Xbox360;
        }
        return family;
    }
    by_name(name).unwrap_or(match vendor {
        // A Microsoft or Logitech pad with no recognisable name still has the Xbox layout.
        Some(MICROSOFT) => Family::XboxOne,
        Some(LOGITECH) => Family::Xbox360,
        Some(SONY) => Family::PlayStation5,
        Some(NINTENDO) => Family::Switch,
        _ => Family::Generic,
    })
}

fn by_ids(vendor: Option<u16>, product: Option<u16>) -> Option<Family> {
    let product = product?;
    Some(match vendor? {
        MICROSOFT if XBOX_360.contains(&product) => Family::Xbox360,
        MICROSOFT => Family::XboxOne,
        SONY if PS3.contains(&product) => Family::PlayStation3,
        SONY if PS4.contains(&product) => Family::PlayStation4,
        SONY if PS5.contains(&product) => Family::PlayStation5,
        NINTENDO => Family::Switch,
        VALVE if product == STEAM_DECK => Family::SteamDeck,
        VALVE if product == STEAM_VIRTUAL => Family::Xbox360,
        _ => return None,
    })
}

fn by_name(name: &str) -> Option<Family> {
    let name = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    Some(if has(&["dualsense", "ps5"]) {
        Family::PlayStation5
    } else if has(&["dualshock 4", "dualshock4", "ps4"]) {
        Family::PlayStation4
    } else if has(&["dualshock 3", "dualshock3", "ps3", "playstation(r)3", "sixaxis"]) {
        Family::PlayStation3
    } else if has(&["playstation", "dualshock"]) {
        Family::PlayStation4
    } else if has(&["steam deck"]) {
        Family::SteamDeck
    } else if has(&["xbox 360", "x360", "xbox360"]) {
        Family::Xbox360
    } else if has(&["xbox", "xinput", "x-box"]) {
        Family::XboxOne
    } else if has(&["pro controller", "joy-con", "joycon", "nintendo", "switch"]) {
        Family::Switch
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_decide_first() {
        let d = |v, p| detect(Some(v), Some(p), "");
        assert_eq!(d(MICROSOFT, 0x028e), Family::Xbox360);
        assert_eq!(d(MICROSOFT, 0x0b12), Family::XboxOne);
        assert_eq!(d(SONY, 0x0268), Family::PlayStation3);
        assert_eq!(d(SONY, 0x09cc), Family::PlayStation4);
        assert_eq!(d(SONY, 0x0ce6), Family::PlayStation5);
        assert_eq!(d(NINTENDO, 0x2009), Family::Switch);
        assert_eq!(d(VALVE, 0x1205), Family::SteamDeck);
        assert_eq!(d(VALVE, 0x11ff), Family::Xbox360);
        assert!(Family::is_steam_virtual(Some(VALVE), Some(0x11ff)));
    }

    #[test]
    fn third_parties_go_by_name() {
        // 8BitDo in Switch mode, Hori's PS4 pad, a PowerA Xbox pad.
        assert_eq!(detect(Some(0x2dc8), Some(0x6001), "8BitDo Pro 2 (Switch)"), Family::Switch);
        assert_eq!(detect(Some(0x0f0d), Some(0x00ee), "HORI PS4 Mini"), Family::PlayStation4);
        assert_eq!(detect(Some(0x20d6), Some(0x2001), "PowerA Xbox Series X"), Family::XboxOne);
        // An 8BitDo in XInput mode, under its own vendor and under Microsoft's.
        assert_eq!(detect(Some(0x2dc8), Some(0x310b), "Controlador XBOX 360 para Windows"), Family::Xbox360);
        assert_eq!(detect(Some(MICROSOFT), Some(0x1234), "Xbox 360 Controller for Windows"), Family::Xbox360);
        // XInput gives no IDs at all.
        assert_eq!(detect(None, None, "Xbox Controller"), Family::XboxOne);
        assert_eq!(detect(None, None, "Xbox 360 Controller"), Family::Xbox360);
    }

    #[test]
    fn known_vendors_with_odd_names_keep_their_layout() {
        assert_eq!(detect(Some(MICROSOFT), None, "Controller"), Family::XboxOne);
        assert_eq!(detect(Some(SONY), None, "Wireless Controller"), Family::PlayStation5);
        assert_eq!(detect(Some(0x1234), Some(0x5678), "USB Gamepad"), Family::Generic);
    }
}
