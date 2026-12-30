//! The clock.

use crate::{Result, definition::Element};

/// The machine's clock.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clock {
    /// Whether it starts at the computer's local time, as Windows expects.
    pub local: bool,
    /// Whether it catches up with ticks it missed.
    pub catches_up: bool,
    /// Whether there is a high precision timer.
    pub hpet: bool,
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
