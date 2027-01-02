//! What each message from the host does on the Mac.

use std::sync::Arc;
use std::thread;

use app_server_core::{Hub, Session, Tracked};
use app_windows_protocol::{self as protocol, Message, WindowRef};

use super::Held;
use crate::{ax, input};

/// The windows whose menus are being read, one reading each.
fn reading() -> &'static std::sync::Mutex<std::collections::BTreeSet<u32>> {
    static READING: std::sync::Mutex<std::collections::BTreeSet<u32>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    &READING
}

pub(super) fn input(hub: &Arc<Hub>, session: &Arc<Session>, held: &mut Held, message: Message) {
    let Held { pointer, keyboard } = held;
    match message {
        Message::Pointer(p) => {
            if let Some(w) = hub.window(p.window) {
                pointer.moved(&w, p.x, p.y);
            }
        }
        Message::Button(b) => {
            if let Some(w) = hub.window(b.window) {
                if b.pressed {
                    raise_if_needed(hub, &w);
                }
                pointer.button(&w, b.button, b.pressed, b.x, b.y);
            }
        }
        Message::Scroll(s) => {
            if let Some(w) = hub.window(s.window) {
                pointer.scroll(&w, s.x, s.y, s.dx, s.dy);
            }
        }
        Message::Key(k) => {
            if let Some(w) = hub.window(k.window) {
                raise_if_needed(hub, &w);
            }
            keyboard.key(k.code, k.pressed, k.modifiers, k.text.as_deref());
        }
        Message::Text(t) => {
            if let Some(w) = hub.window(t.window) {
                raise_if_needed(hub, &w);
            }
            input::text(&t.text);
        }
        Message::Resize(r) => {
            if let Some(w) = hub.window(r.window) {
                ax::resize(w.pid, r.window, r.width, r.height);
            }
        }
        Message::Close(WindowRef { window }) => {
            if let Some(w) = hub.window(window) {
                match w.info.kind {
                    // A menu closes the way a person closes one, with Esc.
                    protocol::WindowKind::Popup => {
                        input::key(1, true, 0, None, false);
                        input::key(1, false, 0, None, false);
                    }
                    protocol::WindowKind::Normal | protocol::WindowKind::Fullscreen => {
                        ax::close(w.pid, window);
                    }
                }
            }
        }
        Message::Focus(WindowRef { window }) => {
            if let Some(w) = hub.window(window) {
                if w.info.kind.is_window() {
                    *hub.focused.lock().unwrap() = Some(window);
                    ax::raise(w.pid, window);
                    // Reading every menu takes a moment; the connection
                    // carries on meanwhile.
                    // One reading per window at a time: a host that
                    // keeps asking gets the one that is under way.
                    if !reading().lock().unwrap().insert(window) {
                        return;
                    }
                    let send = session.sender();
                    let started = thread::Builder::new().name("menus".into()).spawn(move || {
                        let menus = ax::menus(w.pid);
                        reading().lock().unwrap().remove(&window);
                        send(&Message::Menus(protocol::Menus { window, menus }));
                    });
                    if started.is_err() {
                        reading().lock().unwrap().remove(&window);
                    }
                }
            }
        }
        Message::ActivateMenu(pick) => {
            if let Some(w) = hub.window(pick.window) {
                raise_if_needed(hub, &w);
                if let Err(e) = ax::activate_menu(w.pid, &pick.item) {
                    session.error(e);
                }
            }
        }
        other => eprintln!("connection {}: ignoring {other:?}", session.id()),
    }
}

/// Raises a window before input meant for it, when another was raised
/// since: on macOS's one screen windows overlap that the host shows side
/// by side, and a click goes to whatever is on top where it lands.
fn raise_if_needed(hub: &Hub, window: &Tracked) {
    if !window.info.kind.is_window() {
        return;
    }
    let mut focused = hub.focused.lock().unwrap();
    if *focused != Some(window.info.window) {
        *focused = Some(window.info.window);
        ax::raise(window.pid, window.info.window);
    }
}
