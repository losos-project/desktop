//! What one opening of an app came to.

use serde::{Deserialize, Serialize};

use crate::way::Way;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It drew a window, which stayed.
    Opened,
    /// Its window stayed empty.
    Empty,
    /// It ran on without a window.
    NoWindow,
    /// It ended by itself.
    Ended,
    /// The test's own desktop broke.
    Broken,
}

impl Outcome {
    pub const fn words(self) -> &'static str {
        match self {
            Self::Opened => "opens",
            Self::Empty => "shows an empty window",
            Self::NoWindow => "shows no window",
            Self::Ended => "closes by itself",
            Self::Broken => "was not tried",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Seen {
    outcome: Outcome,
    /// Until its first window.
    window_ms: Option<u64>,
    /// Until its window had something in it.
    drawn_ms: Option<u64>,
    /// Its windows at the end, or the last ones it had.
    windows: Vec<String>,
    exit: Option<i32>,
    /// The end of what it printed.
    said: Vec<String>,
}

impl Seen {
    pub fn new(outcome: Outcome, said: Vec<String>) -> Self {
        Self {
            outcome,
            window_ms: None,
            drawn_ms: None,
            windows: Vec::new(),
            exit: None,
            said,
        }
    }

    pub fn broken(why: String) -> Self {
        Self::new(Outcome::Broken, vec![why])
    }

    /// With the windows it had, and when the first came and was drawn in.
    pub fn with(self, windows: Vec<String>, window_ms: Option<u64>, drawn_ms: Option<u64>) -> Self {
        Self {
            window_ms,
            drawn_ms,
            windows,
            ..self
        }
    }

    pub fn ended(self, exit: Option<i32>) -> Self {
        Self { exit, ..self }
    }

    /// With what it printed kept elsewhere than in the session's log.
    pub fn saying(self, said: Vec<String>) -> Self {
        Self { said, ..self }
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    pub fn said(&self) -> &[String] {
        &self.said
    }

    pub fn opened(&self) -> bool {
        self.outcome == Outcome::Opened
    }
}

/// One of an app's openings.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Opening {
    way: Way,
    seconds: u64,
    #[serde(flatten)]
    seen: Seen,
}

impl Opening {
    pub fn of(way: Way, seconds: u64, seen: Seen) -> Self {
        Self { way, seconds, seen }
    }

    pub fn saying(self, said: Vec<String>) -> Self {
        let seen = self.seen.saying(said);
        Self { seen, ..self }
    }

    pub fn way(&self) -> Way {
        self.way
    }

    pub fn seconds(&self) -> u64 {
        self.seconds
    }

    pub fn seen(&self) -> &Seen {
        &self.seen
    }
}
