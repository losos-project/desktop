//! How much a connection is given.

use std::time::Duration;

/// How long, and how much, a connection is given.
#[derive(Clone, Copy)]
pub enum Limit {
    /// Room for messages waiting to be written to one connection: a few
    /// seconds of pictures for a handful of windows.
    Queue,
    /// How long a control message waits for a stuck connection before the
    /// connection is given up on.
    Stall,
}

impl Limit {
    pub fn queue(self) -> usize {
        match self {
            Limit::Queue => 256,
            Limit::Stall => 0,
        }
    }

    pub fn wait(self) -> Duration {
        match self {
            Limit::Queue => Duration::ZERO,
            Limit::Stall => Duration::from_secs(5),
        }
    }
}
