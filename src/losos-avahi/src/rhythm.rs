//! When to ask the network, and when to look what it said.

use std::time::Duration;

/// The times of one question, in tenths of a second. Printers that sleep miss
/// the first asking, so it is repeated, less and less often, as mDNS wants it.
#[derive(Debug, Default)]
pub struct Rhythm {
    now: u32,
    asked: u32,
    /// How long after the last asking the next one is.
    gap: u32,
}

impl Rhythm {
    /// Whether the network is to be asked now.
    pub fn asks(&mut self) -> bool {
        let due = self.gap == 0 || self.now >= self.asked + self.gap;
        if due {
            self.asked = self.now;
            self.gap = (self.gap * 2).clamp(10, 300);
        }
        due
    }

    /// Whether those that are awake have answered by now. CUPS waits for one
    /// second in all.
    pub const fn is_settled(&self) -> bool {
        self.now >= 7
    }

    /// Goes on to the next look, and says how far off it is.
    pub fn next(&mut self) -> Duration {
        let tenths = if self.now < 30 { 1 } else { 20 };
        self.now += tenths;
        Duration::from_millis(u64::from(tenths) * 100)
    }
}
