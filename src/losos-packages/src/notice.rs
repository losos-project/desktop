//! Notifications to the person.

use std::collections::HashMap;

use tracing::warn;
use zbus::{blocking::Connection, zvariant::Value};

/// What a notification says.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    title: &'a str,
    text: &'a str,
    stays: bool,
}

impl<'a> Notice<'a> {
    pub const fn new(title: &'a str, text: &'a str) -> Self {
        Self {
            title,
            text,
            stays: false,
        }
    }

    /// Stays until the person closes it: setting up a system can take an
    /// hour, and a notification is otherwise gone after a few seconds.
    pub const fn until_closed(self) -> Self {
        Self {
            stays: true,
            ..self
        }
    }

    pub fn show(self, bus: &Connection) {
        let (actions, hints) = (Vec::<&str>::new(), HashMap::<&str, Value>::new());
        let icon = "system-software-install";
        let timeout = if self.stays { 0 } else { -1 };
        let what = (
            "Packages", 0_u32, icon, self.title, self.text, actions, hints, timeout,
        );
        let name = Some("org.freedesktop.Notifications");
        let path = "/org/freedesktop/Notifications";
        if let Err(e) = bus.call_method(name, path, name, "Notify", &what) {
            warn!(error = %e, "a notification");
        }
    }
}
