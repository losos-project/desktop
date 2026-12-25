//! Closing the dialog of a request that its app withdrew.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tracing::{debug, info};
use zbus::blocking::Connection;

use crate::stream::Stream;
use crate::{read_frame, CLOSE, REQUEST};

/// How long to wait before the backend is asked again. D-Bus may be
/// starting it, which can take seconds.
const AGAIN: Duration = Duration::from_millis(50);

/// What it takes to close one request on the backend that has it.
pub(super) struct Withdrawal {
    pub(super) bus: Connection,
    pub(super) backend: &'static str,
    pub(super) handle: String,
    /// Whether the backend has answered, after which nothing is open.
    pub(super) answered: Arc<AtomicBool>,
}

impl Withdrawal {
    /// Waits for the relay to withdraw the request, by sending `close` or by
    /// going away, and closes it then. Any other frame is ignored.
    pub(super) fn wait(self, mut relay: impl Stream) {
        let frame = read_frame(&mut relay);
        if !matches!(frame, Ok(Some(ref f)) if f != CLOSE) {
            self.close();
        }
    }

    /// The backend exports the request's object some time after the call
    /// reaches it, and until then says there is none. A `Close` sent only
    /// once would be lost and the dialog would open, so this repeats it until
    /// the backend takes it or has answered.
    fn close(&self) {
        while !self.answered.load(Ordering::SeqCst) {
            let closed = self.bus.call_method(
                Some(self.backend),
                self.handle.as_str(),
                Some(REQUEST),
                "Close",
                &(),
            );
            match closed {
                Ok(_) => {
                    info!(handle = %self.handle, "withdrawn");
                    return;
                }
                Err(zbus::Error::MethodError(name, ..)) => {
                    debug!(handle = %self.handle, error = %name, "not to be closed yet");
                }
                Err(e) => {
                    debug!(handle = %self.handle, error = %e, "Close");
                    return;
                }
            }
            thread::sleep(AGAIN);
        }
    }
}
