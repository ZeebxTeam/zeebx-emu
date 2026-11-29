//! `gilrs` integration (feature `gilrs`).

use crate::{Button, Family};

impl Family {
    /// The family of a `gilrs` gamepad, from its IDs and its system name.
    pub fn from_gilrs(gamepad: &gilrs::Gamepad<'_>) -> Family {
        let family = Family::detect(gamepad.vendor_id(), gamepad.product_id(), gamepad.os_name());
        if family == Family::Generic {
            // The mapping's name sometimes says more than the system's.
            Family::detect(gamepad.vendor_id(), gamepad.product_id(), gamepad.name())
        } else {
            family
        }
    }
}

impl Button {
    /// The button for a `gilrs` button. `gilrs` calls the bumpers `LeftTrigger`/`RightTrigger`
    /// and the triggers `LeftTrigger2`/`RightTrigger2`.
    pub fn from_gilrs(button: gilrs::Button) -> Option<Button> {
        use gilrs::Button as G;
        Some(match button {
            G::South => Button::South,
            G::East => Button::East,
            G::West => Button::West,
            G::North => Button::North,
            G::DPadUp => Button::DPadUp,
            G::DPadDown => Button::DPadDown,
            G::DPadLeft => Button::DPadLeft,
            G::DPadRight => Button::DPadRight,
            G::LeftTrigger => Button::LeftShoulder,
            G::RightTrigger => Button::RightShoulder,
            G::LeftTrigger2 => Button::LeftTrigger,
            G::RightTrigger2 => Button::RightTrigger,
            G::LeftThumb => Button::LeftStickClick,
            G::RightThumb => Button::RightStickClick,
            G::Start => Button::Start,
            G::Select => Button::Select,
            G::Mode => Button::Guide,
            _ => return None,
        })
    }

    /// The `gilrs` button for this one; `None` for the ones `gilrs` has no button for (the
    /// sticks moved, the whole d-pad).
    pub fn to_gilrs(self) -> Option<gilrs::Button> {
        use gilrs::Button as G;
        Some(match self {
            Button::South => G::South,
            Button::East => G::East,
            Button::West => G::West,
            Button::North => G::North,
            Button::DPadUp => G::DPadUp,
            Button::DPadDown => G::DPadDown,
            Button::DPadLeft => G::DPadLeft,
            Button::DPadRight => G::DPadRight,
            Button::LeftShoulder => G::LeftTrigger,
            Button::RightShoulder => G::RightTrigger,
            Button::LeftTrigger => G::LeftTrigger2,
            Button::RightTrigger => G::RightTrigger2,
            Button::LeftStickClick => G::LeftThumb,
            Button::RightStickClick => G::RightThumb,
            Button::Start => G::Start,
            Button::Select => G::Select,
            Button::Guide => G::Mode,
            Button::LeftStick | Button::RightStick | Button::DPad => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gilrs_buttons_round_trip() {
        for button in Button::ALL {
            if let Some(g) = button.to_gilrs() {
                assert_eq!(Button::from_gilrs(g), Some(button));
            }
        }
    }
}
