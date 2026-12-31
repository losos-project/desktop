//! How much a system did by itself. One that works with no window open, on a
//! download, an update or a long calculation, is in use.

use std::time::{Duration, Instant};

use app_support_common::cgroup::Cgroup;

/// What a system had done at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    at: Instant,
    worked: Duration,
    written: u64,
}

impl Load {
    pub fn of(cgroup: &Cgroup) -> Self {
        Self {
            at: Instant::now(),
            worked: Duration::from_micros(cgroup.worked().unwrap_or_default()),
            written: cgroup.written(),
        }
    }

    /// The bytes that a system may write and still be idle: what its own
    /// logs and housekeeping come to in five minutes.
    const fn housekeeping() -> u64 {
        100_000_000
    }

    pub fn age(&self) -> Duration {
        self.at.elapsed()
    }

    /// Whether it did next to nothing between `earlier` and now: less than
    /// half of what one processor could.
    pub fn is_idle_since(&self, earlier: &Self) -> bool {
        let time = self.at.duration_since(earlier.at);
        let worked = self.worked.saturating_sub(earlier.worked);
        worked < time / 2 && self.written.saturating_sub(earlier.written) < Self::housekeeping()
    }

    /// What it did between `earlier` and now, in words.
    pub fn since(&self, earlier: &Self) -> String {
        format!(
            "in {} s it kept a processor busy for {} s and wrote {} MB",
            self.at.duration_since(earlier.at).as_secs(),
            self.worked.saturating_sub(earlier.worked).as_secs(),
            self.written.saturating_sub(earlier.written) / 1_000_000,
        )
    }
}

#[cfg(test)]
mod tests;
