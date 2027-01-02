//! How often the window list is read. Each reading is work for Explorer as
//! well, which owns many of the windows, and Windows has to do next to
//! nothing to be put to sleep (docs/guest-sleep.md).

use std::time::{Duration, Instant};

/// When the list was last read, and whether anyone watched then.
#[derive(Default)]
pub struct Pace {
    last: Option<(Instant, bool)>,
}

impl Pace {
    /// How old the list may get while nobody watches.
    const fn unwatched() -> Duration {
        Duration::from_secs(2)
    }

    /// Whether to read the list `now`: always while someone watches, at once
    /// when that changes, and now and then otherwise.
    pub fn is_due(&mut self, watched: bool, now: Instant) -> bool {
        let due = watched
            || self.last.is_none_or(|(at, was_watched)| {
                was_watched || now.duration_since(at) >= Self::unwatched()
            });
        if due {
            self.last = Some((now, watched));
        }
        due
    }
}

#[cfg(test)]
mod tests;
