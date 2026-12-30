//! The person, asked by the desktop's portal backend, whose dialogs are the
//! portal machine's (docs/portal-machine.md).

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{RecvTimeoutError, channel},
    },
    thread,
    time::Duration,
};

use tracing::warn;
use zbus::{
    blocking::Connection,
    zvariant::{ObjectPath, OwnedValue},
};

use crate::question::Question;

/// Where questions are put, on the person's session bus.
#[derive(Clone, Debug)]
pub struct Asker {
    bus: Connection,
    /// The portal backend that shows the dialog.
    backend: String,
    /// The program that asks, as a part of an object's path.
    program: &'static str,
    asked: Arc<AtomicU64>,
}

impl Asker {
    /// Where every portal backend has its object.
    const fn portal() -> &'static str {
        "/org/freedesktop/portal/desktop"
    }

    #[must_use]
    pub fn new(bus: Connection, backend: String, program: &'static str) -> Self {
        Self {
            bus,
            backend,
            program,
            asked: Arc::default(),
        }
    }

    /// Waits for the answer. There is none if the dialog was closed, could
    /// not be shown, or `is_over`: nobody waits for it any more.
    #[must_use]
    pub fn ask(&self, question: &Question, is_over: &dyn Fn() -> bool) -> Option<bool> {
        let number = self.asked.fetch_add(1, Ordering::Relaxed);
        let handle = format!("{}/request/{}/{number}", Self::portal(), self.program);
        let handle = ObjectPath::try_from(handle).ok()?;
        let (said, answer) = channel();
        let (asker, question, at) = (self.clone(), question.clone(), handle.clone());
        thread::spawn(move || said.send(asker.dialog(&question, &at)));
        let mut closed = false;
        loop {
            match answer.recv_timeout(Duration::from_secs(1)) {
                Ok(Ok(0)) => return Some(true),
                Ok(Ok(1)) => return Some(false),
                Err(RecvTimeoutError::Timeout) if closed => return None,
                Err(RecvTimeoutError::Timeout) if !is_over() => {}
                Err(RecvTimeoutError::Timeout) => {
                    self.close(&handle);
                    closed = true;
                }
                Ok(Err(e)) => {
                    warn!(error = %e, "cannot ask");
                    return None;
                }
                Ok(Ok(_)) | Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Shows the dialog, whose request is at `handle`.
    fn dialog(&self, question: &Question, handle: &ObjectPath) -> zbus::Result<u32> {
        let [app, window, title, subtitle, text] = question.arguments();
        let options = question.options();
        let ask = (handle, app, window, title, subtitle, text, options);
        let interface = Some("org.freedesktop.impl.portal.Access");
        let to = Some(self.backend.as_str());
        let reply = self
            .bus
            .call_method(to, Self::portal(), interface, "AccessDialog", &ask)?;
        let (response, _): (u32, HashMap<String, OwnedValue>) = reply.body().deserialize()?;
        Ok(response)
    }

    fn close(&self, handle: &ObjectPath) {
        let interface = Some("org.freedesktop.impl.portal.Request");
        let to = Some(self.backend.as_str());
        if let Err(e) = self.bus.call_method(to, handle, interface, "Close", &()) {
            warn!(error = %e, "closing a dialog");
        }
    }
}
