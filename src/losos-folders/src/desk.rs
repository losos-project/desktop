//! The person, asked by the desktop's portal backend, whose dialogs are the
//! portal machine's (docs/portal-machine.md).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tracing::{info, warn};
use zbus::blocking::Connection;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use crate::app::Installations;
use crate::place::{Answer, Desk, Place};
use crate::store::Store;

const PORTAL: &str = "/org/freedesktop/portal/desktop";

/// The desk on the person's session bus.
#[derive(Clone)]
pub struct SessionDesk {
    bus: Connection,
    store: Store,
    /// The portal backend that shows the dialog.
    backend: String,
    installed: Arc<Installations>,
    /// Has a file by the name of each app that the desktop opened ahead of
    /// time and has not shown yet (docs/flatpak-apps.md).
    unseen: PathBuf,
    asked: Arc<AtomicU64>,
}

impl SessionDesk {
    #[must_use]
    pub fn new(
        bus: Connection,
        backend: String,
        installed: Arc<Installations>,
        unseen: PathBuf,
    ) -> Self {
        let asked = Arc::default();
        Self {
            store: Store(bus.clone()),
            bus,
            backend,
            installed,
            unseen,
            asked,
        }
    }

    /// The dialog's title, the line under it and its text.
    fn words(&self, place: &Place) -> (String, String, &'static str) {
        let app = place.app.as_str();
        let name = self
            .installed
            .name(&place.app)
            .unwrap_or_else(|| app.to_owned());
        let text = if place.read_only {
            "It can read every file in this folder."
        } else {
            "It can read, change and delete every file in this folder."
        };
        (
            format!("Let {name} open your {} folder?", place.folder),
            app.to_owned(),
            text,
        )
    }

    /// Shows the dialog, whose request is at `handle`.
    fn dialog(&self, place: &Place, handle: &ObjectPath) -> zbus::Result<u32> {
        let (title, subtitle, text) = self.words(place);
        let options = HashMap::from([
            ("grant_label", Value::from("Allow")),
            ("deny_label", Value::from("Don't Allow")),
            ("icon", Value::from("folder")),
        ]);
        let ask = (
            handle,
            place.app.as_str(),
            "",
            title,
            subtitle,
            text,
            options,
        );
        let interface = Some("org.freedesktop.impl.portal.Access");
        let to = Some(self.backend.as_str());
        let reply = self
            .bus
            .call_method(to, PORTAL, interface, "AccessDialog", &ask)?;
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

impl Desk for SessionDesk {
    fn kept(&self, place: &Place) -> Option<Answer> {
        self.store
            .row(&place.folder)
            .get(place.app.as_str())
            .copied()
    }

    fn ask(&self, place: &Place, is_over: &dyn Fn() -> bool) -> Option<Answer> {
        // Nobody opened it, so a question about it would come from nowhere.
        while self.unseen.join(place.app.as_str()).exists() {
            if is_over() {
                return None;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let number = self.asked.fetch_add(1, Ordering::Relaxed);
        let handle = format!("{PORTAL}/request/losos_folders/{number}");
        let Ok(handle) = ObjectPath::try_from(handle) else {
            return None;
        };
        info!(app = place.app.as_str(), folder = place.folder, "asking");
        let (said, answer) = channel();
        let (desk, asked, at) = (self.clone(), place.clone(), handle.clone());
        thread::spawn(move || said.send(desk.dialog(&asked, &at)));
        let mut closed = false;
        loop {
            match answer.recv_timeout(Duration::from_secs(1)) {
                Ok(Ok(0)) if place.read_only => return Some(Answer::Read),
                Ok(Ok(0)) => return Some(Answer::Everything),
                Ok(Ok(1)) => return Some(Answer::Nothing),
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

    fn keep(&self, place: &Place, answer: Answer) {
        if let Err(e) = self.store.keep(place, answer) {
            warn!(error = %e, "keeping an answer");
        }
    }
}
