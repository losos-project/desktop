//! What each input message does on Windows.

use std::sync::Arc;

use app_server_core::{Hub, Locked, Session, Tracked};
use app_windows_protocol::{self as protocol, Message, WindowRef};

use super::Windows;
use crate::input::{Input, Windows as Panes};
use crate::menus::Menus;

impl Windows {
    /// Input and window management messages from a host.
    pub(super) fn control(
        hub: &Arc<Hub>,
        session: &Arc<Session>,
        input: &mut Input,
        message: Message,
    ) {
        match message {
            Message::Pointer(p) => {
                if let Some(w) = hub.window(p.window) {
                    input.moved(&w, p.x, p.y);
                }
            }
            Message::Button(b) => {
                if let Some(w) = hub.window(b.window) {
                    if b.pressed {
                        Self::raise_if_needed(hub, &w);
                    }
                    input.button(&w, b.button, b.pressed, b.x, b.y);
                }
            }
            Message::Scroll(s) => {
                if let Some(w) = hub.window(s.window) {
                    input.scroll(&w, s.x, s.y, s.dx, s.dy);
                }
            }
            Message::Key(k) => {
                if let Some(w) = hub.window(k.window) {
                    Self::raise_if_needed(hub, &w);
                }
                input.key(k.code, k.pressed, k.modifiers, k.text.as_deref());
            }
            Message::Text(t) => {
                if let Some(w) = hub.window(t.window) {
                    Self::raise_if_needed(hub, &w);
                }
                input.text(&t.text);
            }
            Message::Resize(r) => {
                if let Some(w) = hub.window(r.window) {
                    Self::report(session, Panes::resize(&w, r.width, r.height));
                }
            }
            Message::Close(WindowRef { window }) => Self::close(hub, session, input, window),
            Message::Focus(WindowRef { window }) => Self::focus(hub, session, window),
            Message::ActivateMenu(pick) => {
                if hub.window(pick.window).is_some() {
                    Self::report(session, Menus::activate(pick.window, &pick.item));
                }
            }
            other => eprintln!("connection {}: ignoring {other:?}", session.id()),
        }
    }

    fn close(hub: &Hub, session: &Session, input: &mut Input, window: u32) {
        let Some(w) = hub.window(window) else {
            return;
        };
        match w.info.kind {
            // A menu closes the way a person closes one, with Esc.
            protocol::WindowKind::Popup => input.escape(),
            protocol::WindowKind::Normal | protocol::WindowKind::Fullscreen => {
                Self::report(session, Panes::close(window));
            }
        }
    }

    fn focus(hub: &Hub, session: &Session, window: u32) {
        let Some(w) = hub.window(window) else {
            return;
        };
        if w.info.kind.is_window() {
            *hub.focused.locked() = Some(window);
            Self::report(session, Panes::raise(window));
            session.reply(&Message::Menus(protocol::Menus {
                window,
                menus: Menus::read(window),
            }));
        }
    }

    /// Tells the host when something it asked for did not work.
    fn report(session: &Session, result: Result<(), String>) {
        if let Err(e) = result {
            session.error(e);
        }
    }

    /// Raises a window before input meant for it, when another was raised
    /// since: a click goes to whatever is on top where it lands.
    fn raise_if_needed(hub: &Hub, window: &Tracked) {
        if !window.info.kind.is_window() {
            return;
        }
        let mut focused = hub.focused.locked();
        if *focused != Some(window.info.window) {
            *focused = Some(window.info.window);
            if let Err(e) = Panes::raise(window.info.window) {
                eprintln!("{e}");
            }
        }
    }
}
