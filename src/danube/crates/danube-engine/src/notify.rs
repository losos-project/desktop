//! Each download as a desktop notification (docs/danube.md, "Downloads"):
//! one that stays while the file arrives, with its progress and a Cancel
//! button, replaced in place as it moves, and replaced once more by one
//! saying how it ended. derisk serves the notifications
//! (`org.freedesktop.Notifications`, which the sandbox's bus proxy lets
//! Danube talk to); without a server, or without a bus, Danube says what
//! it would have in its own toasts instead.
//!
//! On WebKit's thread, over `GDBus`. One call per notification is in flight
//! at a time: the id the server answers with is what the next one
//! replaces, and a newer card for the same download waits for it (and
//! replaces any card already waiting), so a fast download costs one call
//! a second, not one per chunk.
//!
//! A site's notifications, once the person allowed them (permissions.rs),
//! go the same way, one call each: clicking one brings its tab to the
//! front and runs the page's `onclick`, dismissing it runs `onclose`, and
//! a page closing its own takes the desktop's away.

mod card;
mod download;
mod progress;
mod site;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Instant;

use tracing::{debug, warn};

use crate::later;
use danube_shared::{downloads::DownloadId, Command, DownloadCommand, TabId};
use danube_webkit::{Arg, Bus, Notification, Var};

pub use card::Card;
pub use progress::{percent, progress_body};

const SERVER: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// One download's notification.
#[derive(Default)]
struct Note {
    /// The server's id for it, 0 until the first call answers.
    id: u32,
    in_flight: bool,
    /// The newest card not shown yet.
    waiting: Option<Card>,
    sent: Option<Instant>,
    /// The person closed it while the file was arriving: progress is not
    /// shown again, only how it ended.
    dismissed: bool,
    /// The last card went: forget the download once it is answered.
    ended: bool,
}

pub struct Notifier {
    /// `None` until the first download, and for good once the bus or the
    /// server turned out to be missing.
    bus: Option<Bus>,
    /// Whether anyone serves notifications; `None` until a call says.
    served: Option<bool>,
    notes: HashMap<DownloadId, Note>,
    /// Sites' notifications on screen, by the server's id, with the tab
    /// and origin that showed each.
    sites: HashMap<u32, (Notification, TabId, Option<String>)>,
    me: Weak<RefCell<Notifier>>,
}

impl Notifier {
    pub fn new() -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|me| {
            RefCell::new(Self {
                bus: None,
                served: None,
                notes: HashMap::new(),
                sites: HashMap::new(),
                me: me.clone(),
            })
        })
    }

    /// Takes notification `id` off the desktop.
    fn close(&self, id: u32) {
        if let Some(bus) = &self.bus {
            bus.call(
                SERVER,
                PATH,
                SERVER,
                "CloseNotification",
                &Var::Tuple(vec![Var::U32(id)]),
                |_| {},
            );
        }
    }

    fn connect(&mut self) -> bool {
        match Bus::session() {
            Ok(bus) => {
                let me = self.me.clone();
                bus.on_signal(SERVER, SERVER, PATH, move |signal, args| {
                    if let Some(me) = me.upgrade() {
                        // A signal arrives from the main loop, never from
                        // inside a call made here.
                        if let Ok(mut me) = me.try_borrow_mut() {
                            me.signal(signal, &args);
                        }
                    }
                });
                self.bus = Some(bus);
                true
            }
            Err(error) => {
                warn!(error, "no session bus; downloads are shown as toasts");
                self.served = Some(false);
                false
            }
        }
    }

    /// The person pressed Cancel, or closed a notification.
    fn signal(&mut self, signal: &str, args: &[Arg]) {
        let Some(Arg::U32(id)) = args.first() else {
            return;
        };
        if self.sites.contains_key(id) {
            return self.site_signal(*id, signal, args);
        }
        let Some((&download, note)) = self.notes.iter_mut().find(|(_, n)| n.id == *id) else {
            return;
        };
        match (signal, args.get(1)) {
            ("ActionInvoked", Some(Arg::Str(action))) if action == "cancel" => {
                debug!(download, "cancelled from its notification");
                later(Command::Download(DownloadCommand::Cancel(download)));
            }
            // Closed by the person (reason 2) while it was running: the
            // next card for it is the one that says how it ended, and it
            // is a new notification.
            ("NotificationClosed", Some(Arg::U32(2))) if !note.ended => {
                note.dismissed = true;
                note.id = 0;
                note.waiting = None;
            }
            ("NotificationClosed", _) if note.ended && !note.in_flight => {
                self.notes.remove(&download);
            }
            _ => {}
        }
    }
}
