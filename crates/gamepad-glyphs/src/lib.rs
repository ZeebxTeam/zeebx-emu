//! Button prompt icons that follow the connected controller.
//!
//! A game or launcher that says "press **A** to continue" is wrong on a PlayStation pad, where
//! the same button is **✕**, and on a Nintendo pad, where **A** is the button on the *right*.
//! This crate answers the two questions behind a correct prompt:
//!
//! 1. **Which controller is this?** [`Family::detect`] reads the USB vendor and product IDs (and
//!    falls back to the name the system reports) and tells Xbox 360, Xbox One/Series,
//!    PlayStation 3/4/5, Nintendo Switch, Steam Deck and anything else apart.
//! 2. **What does that button look like on it?** [`glyph`] draws any [`Button`] of any
//!    [`Family`] as a small, self-contained SVG, and [`label`] gives the short text for places
//!    where an icon does not fit.
//!
//! Buttons are **positional**, as SDL and `gilrs` name them: [`Button::South`] is the bottom face
//! button on every pad — **A** on Xbox, **✕** on PlayStation, **B** on Nintendo. Map your actions
//! to positions once, and the prompts follow whatever is plugged in.
//!
//! ```
//! use gamepad_glyphs::{Button, Family, Style, glyph, label};
//!
//! // A DualSense, as the system reports it.
//! let family = Family::detect(Some(0x054c), Some(0x0ce6), "DualSense Wireless Controller");
//! assert_eq!(family, Family::PlayStation5);
//! assert_eq!(label(family, Button::South), "✕");
//!
//! let icon = glyph(family, Button::South, &Style::default());
//! assert!(icon.svg.starts_with("<svg"));
//! ```
//!
//! The SVG is made of paths only — no `<text>`, no fonts, no external references — so it renders
//! the same in a browser, in Qt, or through `resvg` with its `text` feature off. With the
//! `raster` feature, [`raster::render`] turns it into RGBA pixels directly. With the `gilrs`
//! feature, [`Family::from_gilrs`] and the `Button` conversions take `gilrs` types.
//!
//! The icons are drawn for this crate: the button *conventions* (letters, colors and shapes
//! printed on the buttons) are reproduced, the manufacturers' logos are not — the guide button
//! is a generic home symbol on every family.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod detect;
mod font;
mod svg;

#[cfg(feature = "gilrs")]
mod gilrs_support;
#[cfg(feature = "raster")]
pub mod raster;

pub use svg::{Color, Glyph, Shape, Style, badge, glyph};

/// A controller family: the set of button names, shapes and colors a pad prints on itself.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Xbox 360 and pads that copy it (Logitech F310/F710): A B X Y, LB/RB, LT/RT, Back/Start.
    Xbox360,
    /// Xbox One and Xbox Series: A B X Y, LB/RB, LT/RT, View/Menu.
    XboxOne,
    /// DualShock 3: ✕ ○ □ △, L1/R1, L2/R2, Select/Start.
    PlayStation3,
    /// DualShock 4: ✕ ○ □ △, L1/R1, L2/R2, Share/Options.
    PlayStation4,
    /// DualSense: ✕ ○ □ △, L1/R1, L2/R2, Create/Options.
    PlayStation5,
    /// Switch Pro Controller and Joy-Con: B A Y X **by position** (A is on the right), L/R,
    /// ZL/ZR, −/+.
    Switch,
    /// Steam Deck: A B X Y, L1/R1, L2/R2, View/Menu.
    SteamDeck,
    /// Anything else: face buttons are drawn by position (a diamond with the pressed one lit).
    Generic,
}

impl Family {
    /// Every family, in a stable order.
    pub const ALL: [Family; 8] = [
        Family::Xbox360,
        Family::XboxOne,
        Family::PlayStation3,
        Family::PlayStation4,
        Family::PlayStation5,
        Family::Switch,
        Family::SteamDeck,
        Family::Generic,
    ];

    /// A stable lowercase identifier (`"xbox_one"`, `"ps5"`…), for settings files and URLs.
    pub fn id(self) -> &'static str {
        match self {
            Family::Xbox360 => "xbox_360",
            Family::XboxOne => "xbox_one",
            Family::PlayStation3 => "ps3",
            Family::PlayStation4 => "ps4",
            Family::PlayStation5 => "ps5",
            Family::Switch => "switch",
            Family::SteamDeck => "steam_deck",
            Family::Generic => "generic",
        }
    }

    /// The family whose [`Family::id`] is `id`.
    pub fn from_id(id: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|family| family.id() == id)
    }

    /// A human-readable name, in English.
    pub fn display_name(self) -> &'static str {
        match self {
            Family::Xbox360 => "Xbox 360",
            Family::XboxOne => "Xbox",
            Family::PlayStation3 => "PlayStation 3",
            Family::PlayStation4 => "PlayStation 4",
            Family::PlayStation5 => "PlayStation 5",
            Family::Switch => "Nintendo Switch",
            Family::SteamDeck => "Steam Deck",
            Family::Generic => "Generic",
        }
    }

    /// Whether the face buttons carry the Nintendo layout, where the *labels* of the
    /// south/east and west/north pairs are swapped relative to Xbox.
    ///
    /// Useful for the confirm/back convention: Nintendo software confirms with the east button.
    pub fn nintendo_layout(self) -> bool {
        self == Family::Switch
    }

    /// Identifies a controller from its USB vendor and product IDs and the name the system gives
    /// it. Either ID may be unknown (`None`): some backends, such as XInput, do not report them.
    ///
    /// The IDs win when they are conclusive; third-party makers that build pads in several
    /// layouts (8BitDo, Hori, PowerA…) are told apart by the name. Unknown pads are
    /// [`Family::Generic`].
    ///
    /// **Steam Input** hides the real pad behind a virtual Xbox 360 one (vendor `0x28de`, product
    /// `0x11ff`); this returns [`Family::Xbox360`] for it, which is what that virtual pad is. See
    /// [`Family::is_steam_virtual`] to special-case it — on a Steam Deck, for example.
    pub fn detect(vendor: Option<u16>, product: Option<u16>, name: &str) -> Family {
        detect::detect(vendor, product, name)
    }

    /// Whether the IDs are Steam Input's virtual controller, which hides the real one.
    pub fn is_steam_virtual(vendor: Option<u16>, product: Option<u16>) -> bool {
        vendor == Some(detect::VALVE) && product == Some(detect::STEAM_VIRTUAL)
    }
}

/// A button, by position (as SDL and `gilrs` name them).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// The bottom face button: A (Xbox), ✕ (PlayStation), B (Nintendo).
    South,
    /// The right face button: B (Xbox), ○ (PlayStation), A (Nintendo).
    East,
    /// The left face button: X (Xbox), □ (PlayStation), Y (Nintendo).
    West,
    /// The top face button: Y (Xbox), △ (PlayStation), X (Nintendo).
    North,
    /// D-pad up.
    DPadUp,
    /// D-pad down.
    DPadDown,
    /// D-pad left.
    DPadLeft,
    /// D-pad right.
    DPadRight,
    /// The d-pad as a whole ("use the d-pad").
    DPad,
    /// Left bumper: LB, L1, L.
    LeftShoulder,
    /// Right bumper: RB, R1, R.
    RightShoulder,
    /// Left trigger: LT, L2, ZL.
    LeftTrigger,
    /// Right trigger: RT, R2, ZR.
    RightTrigger,
    /// The left stick, moved.
    LeftStick,
    /// The right stick, moved.
    RightStick,
    /// The left stick, pressed: LS, L3.
    LeftStickClick,
    /// The right stick, pressed: RS, R3.
    RightStickClick,
    /// The right center button: Start, Menu, Options, +.
    Start,
    /// The left center button: Back, View, Select, Share, Create, −.
    Select,
    /// The center logo button: Guide, PS, Home.
    Guide,
}

impl Button {
    /// Every button, in a stable order.
    pub const ALL: [Button; 20] = [
        Button::South,
        Button::East,
        Button::West,
        Button::North,
        Button::DPadUp,
        Button::DPadDown,
        Button::DPadLeft,
        Button::DPadRight,
        Button::DPad,
        Button::LeftShoulder,
        Button::RightShoulder,
        Button::LeftTrigger,
        Button::RightTrigger,
        Button::LeftStick,
        Button::RightStick,
        Button::LeftStickClick,
        Button::RightStickClick,
        Button::Start,
        Button::Select,
        Button::Guide,
    ];

    /// A stable snake_case identifier (`"south"`, `"left_shoulder"`…), for files and URLs.
    pub fn id(self) -> &'static str {
        match self {
            Button::South => "south",
            Button::East => "east",
            Button::West => "west",
            Button::North => "north",
            Button::DPadUp => "dpad_up",
            Button::DPadDown => "dpad_down",
            Button::DPadLeft => "dpad_left",
            Button::DPadRight => "dpad_right",
            Button::DPad => "dpad",
            Button::LeftShoulder => "left_shoulder",
            Button::RightShoulder => "right_shoulder",
            Button::LeftTrigger => "left_trigger",
            Button::RightTrigger => "right_trigger",
            Button::LeftStick => "left_stick",
            Button::RightStick => "right_stick",
            Button::LeftStickClick => "left_stick_click",
            Button::RightStickClick => "right_stick_click",
            Button::Start => "start",
            Button::Select => "select",
            Button::Guide => "guide",
        }
    }

    /// The button whose [`Button::id`] is `id`.
    pub fn from_id(id: &str) -> Option<Button> {
        Button::ALL.into_iter().find(|button| button.id() == id)
    }
}

/// The short text printed on (or used for) `button` on `family`: `"A"`, `"✕"`, `"LB"`, `"L2"`,
/// `"ZR"`, `"Menu"`, `"+"`.
///
/// For places where an icon does not fit — a tooltip, a log line, a screen reader. The PlayStation
/// shapes are Unicode symbols (✕ ○ □ △), which not every font has.
pub fn label(family: Family, button: Button) -> &'static str {
    use Button::*;
    use Family::*;
    match (family, button) {
        (PlayStation3 | PlayStation4 | PlayStation5, South) => "✕",
        (PlayStation3 | PlayStation4 | PlayStation5, East) => "○",
        (PlayStation3 | PlayStation4 | PlayStation5, West) => "□",
        (PlayStation3 | PlayStation4 | PlayStation5, North) => "△",
        (Switch, South) => "B",
        (Switch, East) => "A",
        (Switch, West) => "Y",
        (Switch, North) => "X",
        (Generic, South) => "1",
        (Generic, East) => "2",
        (Generic, West) => "3",
        (Generic, North) => "4",
        (_, South) => "A",
        (_, East) => "B",
        (_, West) => "X",
        (_, North) => "Y",

        (_, DPadUp) => "↑",
        (_, DPadDown) => "↓",
        (_, DPadLeft) => "←",
        (_, DPadRight) => "→",
        (_, DPad) => "D-Pad",

        (Xbox360 | XboxOne, LeftShoulder) => "LB",
        (Xbox360 | XboxOne, RightShoulder) => "RB",
        (Xbox360 | XboxOne, LeftTrigger) => "LT",
        (Xbox360 | XboxOne, RightTrigger) => "RT",
        (Switch, LeftShoulder) => "L",
        (Switch, RightShoulder) => "R",
        (Switch, LeftTrigger) => "ZL",
        (Switch, RightTrigger) => "ZR",
        (_, LeftShoulder) => "L1",
        (_, RightShoulder) => "R1",
        (_, LeftTrigger) => "L2",
        (_, RightTrigger) => "R2",

        (_, LeftStick) => "L",
        (_, RightStick) => "R",
        (Xbox360 | XboxOne | Switch, LeftStickClick) => "LS",
        (Xbox360 | XboxOne | Switch, RightStickClick) => "RS",
        (_, LeftStickClick) => "L3",
        (_, RightStickClick) => "R3",

        (Xbox360 | Generic | PlayStation3, Start) => "Start",
        (Xbox360, Select) => "Back",
        (XboxOne | SteamDeck, Start) => "Menu",
        (XboxOne | SteamDeck, Select) => "View",
        (PlayStation3 | Generic, Select) => "Select",
        (PlayStation4 | PlayStation5, Start) => "Options",
        (PlayStation4, Select) => "Share",
        (PlayStation5, Select) => "Create",
        (Switch, Start) => "+",
        (Switch, Select) => "−",

        (PlayStation3 | PlayStation4 | PlayStation5, Guide) => "PS",
        (Switch, Guide) => "Home",
        (SteamDeck, Guide) => "Steam",
        (_, Guide) => "Guide",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for family in Family::ALL {
            assert_eq!(Family::from_id(family.id()), Some(family));
        }
        for button in Button::ALL {
            assert_eq!(Button::from_id(button.id()), Some(button));
        }
        assert_eq!(Family::from_id("nope"), None);
        assert_eq!(Button::from_id("nope"), None);
    }

    #[test]
    fn nintendo_swaps_the_labels_not_the_positions() {
        assert_eq!(label(Family::XboxOne, Button::South), "A");
        assert_eq!(label(Family::Switch, Button::South), "B");
        assert_eq!(label(Family::Switch, Button::East), "A");
        assert!(Family::Switch.nintendo_layout());
        assert!(!Family::XboxOne.nintendo_layout());
    }

    #[test]
    fn every_button_of_every_family_has_a_label_and_an_icon() {
        for family in Family::ALL {
            for button in Button::ALL {
                assert!(!label(family, button).is_empty());
                let icon = glyph(family, button, &Style::default());
                assert!(icon.svg.starts_with("<svg"), "{family:?} {button:?}");
                assert!(icon.svg.ends_with("</svg>"));
                assert!(!icon.svg.contains("<text"), "paths only");
                assert!(icon.width >= icon.height);
            }
        }
    }
}
