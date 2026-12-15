//! Telling hosts when the guest's clipboard changes.

use std::thread;
use std::time::Duration;

use app_windows_protocol::{self as protocol, Message};

use crate::{Guest, Hub};

/// Sends the clipboard's text to watching connections whenever someone on
/// the guest copies something. Guests that have no notification for it
/// give a change count, which is read twice a second, as every clipboard
/// manager does.
pub fn watch<G: Guest>(guest: &G, hub: &Hub) {
    let mut seen = guest.clipboard().0;
    loop {
        thread::sleep(Duration::from_millis(500));
        let (count, text) = guest.clipboard();
        if count == seen {
            continue;
        }
        seen = count;
        let Some(text) = text else { continue };
        if !hub.remember_clipboard(&text) {
            continue;
        }
        hub.broadcast(&Message::Clipboard(protocol::Clipboard { text }));
    }
}
