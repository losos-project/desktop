//! A site's notifications: shown one call each, replaced by tag within an
//! origin, clicked, and closed from either side.

use std::cell::Cell;
use std::rc::Rc;

use tracing::warn;

use super::{Notifier, PATH, SERVER};
use crate::{emit, later};
use danube_shared::{Command, Event, TabId};
use danube_webkit::{Arg, Notification, Var};

impl Notifier {
    /// Shows a site's `notification` from tab `tab`, whose page is at
    /// `host`; a tag replaces one shown by the same origin.
    pub fn show_site(
        &mut self,
        notification: Notification,
        tab: TabId,
        host: &str,
        origin: Option<&str>,
    ) {
        let (title, body) = (notification.title(), notification.body());
        if self.served == Some(false) || (self.bus.is_none() && !self.connect()) {
            return emit(Event::Notice(if body.is_empty() {
                title
            } else {
                format!("{title}: {body}")
            }));
        }
        let Some(bus) = &self.bus else { return };
        let tag = notification.tag();
        let replaces = self
            .sites
            .iter()
            .find(|(_, (shown, _, shown_origin))| {
                same_origin_tag(
                    origin,
                    tag.as_deref(),
                    shown_origin.as_deref(),
                    shown.tag().as_deref(),
                )
            })
            .map_or(0, |(id, _)| *id);
        // The page closed it (or the person did, through the server): the
        // desktop's goes too. Listened for before `Notify` is called, since
        // a page can close it while the call is in flight: then the id the
        // server answers with is closed as soon as it comes.
        let shown: Rc<Cell<Option<u32>>> = Rc::default();
        let closed = Rc::new(Cell::new(false));
        let me = self.me.clone();
        let (on_shown, on_closed) = (shown.clone(), closed.clone());
        notification.on_closed(move |_| {
            on_closed.set(true);
            let Some(id) = on_shown.get() else { return };
            let Some(me) = me.upgrade() else { return };
            let Ok(mut me) = me.try_borrow_mut() else {
                return;
            };
            if me.sites.remove(&id).is_some() {
                me.close(id);
            }
        });
        let me = self.me.clone();
        let args = site_args(replaces, &title, &body, host);
        let origin = origin.map(str::to_owned);
        bus.call(SERVER, PATH, SERVER, "Notify", &args, move |reply| {
            let Some(me) = me.upgrade() else { return };
            let Ok(mut me) = me.try_borrow_mut() else {
                return;
            };
            let id = match reply.as_deref() {
                Ok([Arg::U32(id), ..]) => *id,
                Ok(_) => return,
                Err(error) => {
                    warn!(
                        error,
                        "nothing shows notifications; a site's is shown as a toast"
                    );
                    me.served = Some(false);
                    return emit(Event::Notice(title));
                }
            };
            me.served = Some(true);
            if closed.get() {
                return me.close(id);
            }
            shown.set(Some(id));
            me.sites.insert(id, (notification, tab, origin));
        });
    }

    pub(super) fn site_signal(&mut self, id: u32, signal: &str, args: &[Arg]) {
        match (signal, args.get(1)) {
            ("ActionInvoked", Some(Arg::Str(action))) if action == "default" => {
                if let Some((notification, tab, _)) = self.sites.get(&id) {
                    later(Command::Activate(*tab));
                    notification.clicked();
                }
            }
            ("NotificationClosed", reason) => {
                // Taken out first: `close` emits `closed`, whose handler
                // would close it on the server again.
                if let Some((notification, _, _)) = self.sites.remove(&id) {
                    // Dismissed by the person (2); not expired or replaced.
                    if reason == Some(&Arg::U32(2)) {
                        notification.close();
                    }
                }
            }
            _ => {}
        }
    }
}

fn same_origin_tag(
    origin: Option<&str>,
    tag: Option<&str>,
    shown_origin: Option<&str>,
    shown_tag: Option<&str>,
) -> bool {
    matches!(
        (origin, tag, shown_origin, shown_tag),
        (Some(origin), Some(tag), Some(shown_origin), Some(shown_tag))
            if origin == shown_origin && tag == shown_tag
    )
}

/// `Notify`'s arguments for a site's notification: what the page said,
/// and which site said it, so that a page cannot pass its words off as
/// the system's.
fn site_args(replaces: u32, title: &str, body: &str, host: &str) -> Var {
    let body = match (body.is_empty(), host.is_empty()) {
        (_, true) => body.to_owned(),
        (true, false) => host.to_owned(),
        (false, false) => format!("{body}\n{host}"),
    };
    Var::Tuple(vec![
        Var::Str("Danube".into()),
        Var::U32(replaces),
        Var::Str("org.losos.Danube".into()),
        Var::Str(title.to_owned()),
        Var::Str(body),
        Var::Strings(vec!["default".into(), "Open".into()]),
        Var::Dict(vec![(
            "desktop-entry".into(),
            Var::Str("org.losos.Danube".into()),
        )]),
        Var::I32(-1),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_notification_tags_are_scoped_to_the_origin() {
        assert!(same_origin_tag(
            Some("https://a.example"),
            Some("message"),
            Some("https://a.example"),
            Some("message")
        ));
        assert!(!same_origin_tag(
            Some("https://a.example"),
            Some("message"),
            Some("https://b.example"),
            Some("message")
        ));
        assert!(!same_origin_tag(
            None,
            Some("message"),
            None,
            Some("message")
        ));
    }

    #[test]
    fn site_notifications_say_which_site() {
        let Var::Tuple(args) = site_args(0, "New message", "Hi", "chat.example") else {
            panic!()
        };
        assert_eq!(args[3], Var::Str("New message".into()));
        assert_eq!(args[4], Var::Str("Hi\nchat.example".into()));
        assert_eq!(args[5], Var::Strings(vec!["default".into(), "Open".into()]));
        let Var::Tuple(args) = site_args(5, "Ping", "", "chat.example") else {
            panic!()
        };
        assert_eq!(args[1], Var::U32(5));
        assert_eq!(args[4], Var::Str("chat.example".into()));
    }
}
