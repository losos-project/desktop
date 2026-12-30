//! macOS' sign that it has not found the disk it starts from.

use std::time::Duration;

use crate::{guest::Guest, monitor::Monitor, places::Places};

/// What is to be made of the sign. macOS goes on looking for its disk behind
/// it, and on a slow PC may still find it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sign {
    Hidden,
    /// Up for a while at most, so macOS may only be slow.
    Shown,
    /// Up for so long that macOS will not find its disk any more.
    Stays,
}

impl Sign {
    pub fn on(guest: Guest) -> Self {
        let places = Places::of(guest);
        if Monitor(guest).shows_stop_sign() {
            Self::after(places.sign_age())
        } else {
            places.sign_gone();
            Self::Hidden
        }
    }

    fn after(shown: Duration) -> Self {
        if shown < Duration::from_mins(30) {
            Self::Shown
        } else {
            Self::Stays
        }
    }
}

#[cfg(test)]
mod tests;
