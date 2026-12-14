//! What each input message does on Windows.

use std::sync::Arc;

use app_server_core::{Hub, Session, Tracked};
use app_windows_protocol::{self as protocol, Message, WindowRef};

use crate::{input, menus};

use super::Held;

impl Held {
    /// Input and window management messages from a host.
    pub fn dispatch(&mut self, hub: &Arc<Hub>, session: &Arc<Session>, message: Message) {
        let Held { pointer, keyboard } = self;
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
                    input::resize(&w, r.width, r.height);
                }
            }
            Message::Close(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    match w.info.kind {
                        // A menu closes the way a person closes one, with Esc.
                        protocol::WindowKind::Popup => input::escape(),
                        protocol::WindowKind::Normal => input::close(window),
                    }
                }
            }
            Message::Focus(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    if w.info.kind == protocol::WindowKind::Normal {
                        *hub.focused.lock().unwrap() = Some(window);
                        input::raise(window);
                        session.reply(&Message::Menus(protocol::Menus {
                            window,
                            menus: menus::read(window),
                        }));
                    }
                }
            }
            Message::ActivateMenu(pick) => {
                if hub.window(pick.window).is_some() {
                    if let Err(e) = menus::activate(pick.window, &pick.item) {
                        session.error(e);
                    }
                }
            }
            other => eprintln!("connection {}: ignoring {other:?}", session.id()),
        }
    }
}

/// Raises a window before input meant for it, when another was raised
/// since: a click goes to whatever is on top where it lands.
fn raise_if_needed(hub: &Hub, window: &Tracked) {
    if window.info.kind != protocol::WindowKind::Normal {
        return;
    }
    let mut focused = hub.focused.lock().unwrap();
    if *focused != Some(window.info.window) {
        *focused = Some(window.info.window);
        input::raise(window.info.window);
    }
}
