//! What each message from a host asks the core to do.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use app_windows_protocol::{self as protocol, Message, WindowRef};

use crate::connection::Connection;
use crate::locked::Locked;
use crate::{Guest, Hub, Session, Tracked};

/// A connection's messages, handled against one guest.
pub struct Dispatch<'a, G: Guest> {
    guest: &'a Arc<G>,
    hub: &'a Arc<Hub>,
    session: &'a Arc<Session>,
}

impl<'a, G: Guest> Dispatch<'a, G> {
    pub fn new(guest: &'a Arc<G>, hub: &'a Arc<Hub>, session: &'a Arc<Session>) -> Self {
        Dispatch {
            guest,
            hub,
            session,
        }
    }

    pub fn handle(&self, state: &mut Connection<G::Connection>, message: Message) {
        let (guest, hub, session) = (self.guest, self.hub, self.session);
        match message {
            Message::ListApps => session.reply(&Message::Apps(guest.apps())),
            Message::Launch(launch) => {
                let started = match (launch.id(), launch.file().map(Path::new)) {
                    ("", Some(file)) => G::open_file(file),
                    (id, file) => guest.launch(id, file),
                };
                if let Err(e) = started {
                    session.error(e);
                }
            }
            Message::Watch => self.watch(),
            Message::Keyframe(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    w.keyframe.store(true, Ordering::Relaxed);
                }
            }
            Message::Clipboard(c) => {
                // Remembered so the clipboard thread does not send it back.
                hub.remember_clipboard(&c.text);
                guest.set_clipboard(&c.text);
            }
            Message::FileStart(_) | Message::FileData(_) | Message::FileEnd(_) => {
                self.file(state, message);
            }
            Message::Pointer(_)
            | Message::Button(_)
            | Message::Scroll(_)
            | Message::Key(_)
            | Message::Text(_)
            | Message::Resize(_)
            | Message::Close(_)
            | Message::Focus(_)
            | Message::ActivateMenu(_) => guest.input(hub, session, &mut state.guest, message),
            other => eprintln!("connection {}: ignoring {other:?}", session.id()),
        }
    }

    /// Everything already open, as if it had just opened, each with a
    /// keyframe coming so this connection can start decoding.
    fn watch(&self) {
        let windows: Vec<Tracked> = self.hub.windows.locked().values().cloned().collect();
        self.session.begin_watching();
        for w in windows {
            self.session.reply(&Message::WindowOpened(w.info.clone()));
            w.keyframe.store(true, Ordering::Relaxed);
        }
    }

    fn file(&self, state: &mut Connection<G::Connection>, message: Message) {
        let session = self.session;
        let failed = match message {
            Message::FileStart(start) => {
                let name = start.name.clone();
                state.incoming.start(&start).map(|()| {
                    eprintln!("connection {}: receiving {name}", session.id());
                })
            }
            Message::FileData(data) => state.incoming.data(&data),
            Message::FileEnd(protocol::FileRef { file }) => {
                state.incoming.end(file).map(|(saved, failed)| {
                    eprintln!(
                        "connection {}: saved {}{}",
                        session.id(),
                        saved.path,
                        if saved.opened { " and opened it" } else { "" }
                    );
                    session.reply(&Message::FileSaved(saved));
                    if let Some(message) = failed {
                        session.error(message);
                    }
                })
            }
            _ => Ok(()),
        };
        if let Err(message) = failed {
            session.error(message);
        }
    }
}
