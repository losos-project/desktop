//! When to ask ScreenCaptureKit again for what it has not given yet.

use std::time::{Duration, Instant};

/// How long the first wait is, and the longest one.
const FIRST: Duration = Duration::from_millis(200);
const LONGEST: Duration = Duration::from_secs(10);

/// A wait that doubles each time.
pub(super) struct Backoff {
    since: Instant,
    wait: Duration,
}

impl Backoff {
    pub(super) fn new() -> Self {
        Self {
            since: Instant::now(),
            wait: FIRST,
        }
    }

    /// Whether the wait is over.
    pub(super) fn due(&self) -> bool {
        self.since.elapsed() >= self.wait
    }

    /// Waits again, twice as long as the last time.
    pub(super) fn again(&mut self) {
        self.since = Instant::now();
        self.wait = (self.wait * 2).min(LONGEST);
    }
}
