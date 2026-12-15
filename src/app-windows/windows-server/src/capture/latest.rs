//! The newest picture of a window, handed from the capture thread to the
//! thread that encodes it.

use app_server_core::Locked;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// The newest picture, and how many there have been.
#[derive(Default)]
struct State {
    bgra: Vec<u8>,
    width: u32,
    height: u32,
    count: u64,
    closed: bool,
}

/// What a wait for a picture found.
#[derive(Debug, PartialEq, Eq)]
pub enum Waited {
    /// A picture newer than the last one seen.
    Fresh,
    /// Nothing new yet.
    Idle,
    /// The window is gone.
    Closed,
}

/// A picture slot with a way to wait for the next one.
#[derive(Default)]
pub struct Latest {
    state: Mutex<State>,
    changed: Condvar,
}

impl Latest {
    pub fn put(&self, bgra: &[u8], width: u32, height: u32) {
        let mut state = self.state.locked();
        state.bgra.clear();
        state.bgra.extend_from_slice(bgra);
        (state.width, state.height) = (width, height);
        state.count += 1;
        self.changed.notify_all();
    }

    pub fn close(&self) {
        self.state.locked().closed = true;
        self.changed.notify_all();
    }

    /// Waits up to `timeout` for a picture after number `seen`, and says
    /// which number is there now.
    pub fn wait(&self, seen: u64, timeout: Duration) -> (Waited, u64) {
        let state = self.state.locked();
        let (state, _) = self
            .changed
            .wait_timeout_while(state, timeout, |s| s.count == seen && !s.closed)
            .unwrap();
        let waited = if state.closed {
            Waited::Closed
        } else if state.count == seen {
            Waited::Idle
        } else {
            Waited::Fresh
        };
        (waited, state.count)
    }

    /// Reads the newest picture, if there has been one.
    pub fn read<R>(&self, f: impl FnOnce(&[u8], u32, u32) -> R) -> Option<R> {
        let state = self.state.locked();
        (state.count > 0).then(|| f(&state.bgra, state.width, state.height))
    }
}
