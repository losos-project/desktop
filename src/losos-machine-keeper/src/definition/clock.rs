//! The clock.

use crate::{Result, definition::Element};

/// The machine's clock.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clock {
    local: bool,
    catches_up: bool,
    hpet: bool,
}

impl Clock {
    /// Whether it starts at the computer's local time, as Windows expects.
    #[must_use]
    pub fn local(&self) -> bool {
        self.local
    }

    /// Whether it catches up with ticks it missed.
    #[must_use]
    pub fn catches_up(&self) -> bool {
        self.catches_up
    }

    /// Whether there is a high precision timer.
    #[must_use]
    pub fn hpet(&self) -> bool {
        self.hpet
    }
}

impl Clock {
    pub(super) fn read(domain: Element) -> Result<Clock> {
        let Some(clock) = domain.child("clock") else {
            return Ok(Clock {
                local: false,
                catches_up: false,
                hpet: true,
            });
        };
        let timer = |name: &str| {
            clock
                .each("timer")
                .find(|timer| timer.attribute("name") == Some(name))
        };
        let local = match clock.attribute("offset") {
            Some("localtime") => true,
            Some("utc") | None => false,
            Some(_) => return Err(clock.unsupported("offset")),
        };
        Ok(Clock {
            local,
            catches_up: timer("rtc")
                .is_some_and(|rtc| rtc.attribute("tickpolicy") == Some("catchup")),
            hpet: timer("hpet").is_none_or(|hpet| hpet.attribute("present") != Some("no")),
        })
    }
}
