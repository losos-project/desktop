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
    pub outcome: Outcome,
    /// Until its first window.
    pub window_ms: Option<u64>,
    /// Until its window had something in it.
    pub drawn_ms: Option<u64>,
    /// Its windows at the end, or the last ones it had.
    pub windows: Vec<String>,
    pub exit: Option<i32>,
    /// The end of what it printed.
    pub said: Vec<String>,
}

impl Seen {
    pub fn broken(why: String) -> Self {
        Self {
            outcome: Outcome::Broken,
            window_ms: None,
            drawn_ms: None,
            windows: Vec::new(),
            exit: None,
            said: vec![why],
        }
    }

    pub fn opened(&self) -> bool {
        self.outcome == Outcome::Opened
    }
}

/// One of an app's openings.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Opening {
    pub way: Way,
    pub seconds: u64,
    #[serde(flatten)]
    pub seen: Seen,
}
