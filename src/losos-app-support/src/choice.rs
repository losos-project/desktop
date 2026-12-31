//! Which system macOS app support runs here (macos-app-support-choose.sh).

use std::fs;

use app_support_common::sleep::Sleep;

use crate::{guest::Guest, places::Places};

/// The person's answer to the question a PC that is not a Mac gets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choice {
    /// No question: this is a Mac, or the guest is Windows.
    Unasked,
    /// Not answered.
    Open,
    /// macOS, where Apple's licence does not allow it.
    MacOs,
    PureDarwin,
}

impl Choice {
    pub fn on(guest: Guest) -> Self {
        let places = Places::of(guest);
        if guest == Guest::Windows || Self::is_a_mac() {
            Self::Unasked
        } else if places.noted("not-a-mac-accepted") {
            Self::MacOs
        } else if places.noted("puredarwin-chosen") {
            Self::PureDarwin
        } else {
            Self::Open
        }
    }

    /// Whether the person answered, and so can change their mind.
    pub fn is_answer(self) -> bool {
        matches!(self, Self::MacOs | Self::PureDarwin)
    }

    /// The sleep of `guest`, or of what runs in its place.
    pub fn sleep(self, guest: Guest) -> Sleep {
        Sleep::of(match self {
            Self::PureDarwin => "puredarwin",
            _ => guest.prefix(),
        })
    }

    fn is_a_mac() -> bool {
        fs::read_to_string("/sys/class/dmi/id/sys_vendor")
            .is_ok_and(|vendor| vendor.trim() == "Apple Inc.")
    }
}
