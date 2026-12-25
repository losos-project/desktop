//! The requests running now, and the object each has on the session bus.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crossbeam_channel::{bounded, Receiver, Sender};
use zbus::blocking::Connection;

use crate::REQUEST;

/// The requests running now, by their object path, each with the way to
/// withdraw it.
#[derive(Clone, Default)]
pub(super) struct Running(Arc<Mutex<HashMap<String, Sender<()>>>>);

impl Running {
    /// The request at `path` runs from here until what this returns is
    /// dropped. Called before the next message is read from the bus, so a
    /// `Close` that follows the request finds it.
    pub(super) fn begin(&self, path: &str) -> InProgress {
        let (close, withdrawn) = bounded(1);
        self.0.lock().unwrap().insert(path.to_owned(), close);
        InProgress {
            running: self.clone(),
            path: path.to_owned(),
            withdrawn,
        }
    }

    pub(super) fn has(&self, path: &str) -> bool {
        self.0.lock().unwrap().contains_key(path)
    }

    /// Withdraws the request at `path`, if one runs there. Once is enough:
    /// another `Close` changes nothing.
    pub(super) fn close(&self, path: &str) {
        if let Some(close) = self.0.lock().unwrap().get(path) {
            let _ = close.try_send(());
        }
    }
}

/// One running request, whose object is gone once this is dropped.
pub(super) struct InProgress {
    running: Running,
    path: String,
    withdrawn: Receiver<()>,
}

impl InProgress {
    /// Tells the frontend that the request's object can take a `Close`.
    pub(super) fn announce(&self, bus: &Connection) -> zbus::Result<()> {
        bus.emit_signal(None::<&str>, self.path.as_str(), REQUEST, "Created", &())
    }

    /// Gets a message once the frontend has withdrawn the request, and is
    /// disconnected once the request is over.
    pub(super) fn withdrawn(&self) -> Receiver<()> {
        self.withdrawn.clone()
    }
}

impl Drop for InProgress {
    fn drop(&mut self) {
        self.running.0.lock().unwrap().remove(&self.path);
    }
}
