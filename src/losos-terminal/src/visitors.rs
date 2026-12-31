//! The windows that have a shell in the container.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use miette::{IntoDiagnostic, Result};

use crate::place::Folder;

/// Which programs' namespaces a window's shell goes into.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// The container's first, by the computer's number.
    first: u32,
    /// The one whose user namespace the shells are in, by the container's.
    holder: u32,
}

impl Way {
    pub const fn new(first: u32, holder: u32) -> Self {
        Self { first, holder }
    }

    pub const fn first(self) -> u32 {
        self.first
    }

    pub const fn holder(self) -> u32 {
        self.holder
    }
}

/// A window that comes while the container ends would find it gone, so it
/// ends only with none there, and lets none in from then on.
#[derive(Clone, Debug, Default)]
pub struct Visitors(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    there: usize,
    closed: bool,
}

impl Visitors {
    /// Tells each window the way in. Nothing in the container can change it.
    pub fn serve(&self, folder: &Folder, way: Way) -> Result<()> {
        let listener = UnixListener::bind(folder.visitors()).into_diagnostic()?;
        let visitors = self.clone();
        thread::spawn(move || {
            for window in listener.incoming().flatten() {
                let visitors = visitors.clone();
                thread::spawn(move || visitors.welcome(window, way));
            }
        });
        Ok(())
    }

    fn welcome(&self, mut window: UnixStream, way: Way) {
        if !self.change(|state| {
            state.there += usize::from(!state.closed);
            !state.closed
        }) {
            return;
        }
        let _ = writeln!(window, "{} {}", way.first, way.holder);
        // It holds the connection for as long as its shell runs.
        let _ = window.read(&mut [0]);
        self.change(|state| {
            state.there -= 1;
            true
        });
    }

    /// Whether the container may end now.
    pub fn close(&self) -> bool {
        self.change(|state| {
            state.closed = state.there == 0;
            state.closed
        })
    }

    fn change(&self, change: impl FnOnce(&mut State) -> bool) -> bool {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests;
