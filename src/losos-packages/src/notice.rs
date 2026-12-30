//! Notifications to the person.

use std::collections::HashMap;

use tracing::warn;
use zbus::{blocking::Connection, zvariant::Value};

/// What a notification says.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    title: &'a str,
    text: &'a str,
}

impl<'a> Notice<'a> {
    pub const fn new(title: &'a str, text: &'a str) -> Self {
        Self { title, text }
    }

    pub fn show(self, bus: &Connection) {
        let (actions, hints) = (Vec::<&str>::new(), HashMap::<&str, Value>::new());
        let icon = "system-software-install";
        let what = (
            "Packages", 0_u32, icon, self.title, self.text, actions, hints, -1,
        );
        let name = Some("org.freedesktop.Notifications");
        let path = "/org/freedesktop/Notifications";
        if let Err(e) = bus.call_method(name, path, name, "Notify", &what) {
            warn!(error = %e, "a notification");
        }
    }
}
