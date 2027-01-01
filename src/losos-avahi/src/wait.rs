//! How long a question is open.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};

/// Held for as long as somebody wants the answers.
#[derive(Debug)]
pub struct Wanted {
    _open: Sender<()>,
}

/// What looks for the answers waits with this.
#[derive(Debug)]
pub struct Wait(Receiver<()>);

impl Wait {
    pub fn new() -> (Wanted, Self) {
        let (open, wait) = mpsc::channel();
        (Wanted { _open: open }, Self(wait))
    }

    /// Waits for `time`, and says whether the answers are wanted still.
    pub fn is_wanted_after(&self, time: Duration) -> bool {
        self.0.recv_timeout(time) == Err(RecvTimeoutError::Timeout)
    }
}
