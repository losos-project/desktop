//! The ways into the runtime: the engine's calls, the window's commands and
//! the pages' script messages, each with the engine borrowed beside it.

use serde_json::json;
use tracing::{debug, warn};

use super::Runtime;
use crate::engine::{try_with, Engine, TabChange};
use crate::extensions::context::Origin;
use crate::shared::ExtCommand;
use crate::webkit::Reply;

/// Runs `f` with the engine's runtime taken out, so both can be borrowed;
/// `None` when the engine has none. What happened to the tabs meanwhile
/// (`f` may open or close one) and the answers contexts that went away
/// still owe are dealt with before the runtime goes back.
pub fn with<R>(e: &mut Engine, f: impl FnOnce(&mut Runtime, &mut Engine) -> R) -> Option<R> {
    let mut rt = e.extensions.take()?;
    let result = f(&mut rt, e);
    loop {
        let changes = std::mem::take(&mut e.tab_changes);
        let dropped = std::mem::take(&mut rt.dropped);
        if changes.is_empty() && dropped.is_empty() {
            break;
        }
        for change in changes {
            rt.tab_change(e, change);
        }
        for done in dropped {
            done(&mut rt, e, Err("the context went away".into()));
        }
    }
    e.extensions = Some(rt);
    Some(result)
}

/// Tells the runtime what happened to a tab, now or, when the runtime is
/// busy (it opened or closed the tab itself), as soon as it is done.
pub fn notify(e: &mut Engine, change: TabChange) {
    if e.extensions.is_some() {
        with(e, |rt, e| rt.tab_change(e, change));
    } else {
        e.tab_changes.push(change);
    }
}

/// Routes a script message to the runtime; a reply the engine cannot take
/// now is an error the page sees, rather than a promise that never settles.
pub(super) fn message(origin: Origin, text: String, reply: Reply) {
    let taken = try_with(|e| with(e, |rt, e| rt.handle(e, origin, text, reply)));
    // `reply` moved into the closure; if the engine was busy the closure
    // never ran and the reply dropped, which WebKit reports to the page.
    if taken.is_none() {
        debug!("a script message arrived while the engine was busy");
    }
}

impl Runtime {
    /// A command from the window, derisk, or a later `danube` run.
    pub fn command(&mut self, e: &mut Engine, command: ExtCommand) {
        match command {
            ExtCommand::Action(ext) => {
                self.pressed(e, &ext);
                self.action(e, &ext);
            }
            ExtCommand::ClosePopup => self.close_popup(e),
            ExtCommand::PopupInput(inputs) => self.popup_input(e, inputs),
            ExtCommand::Options(ext) => self.open_options(e, &ext),
            ExtCommand::Enable(ext, enabled) => {
                if let Err(error) = self.store.set_enabled(&ext, enabled) {
                    warn!(error = %error, "cannot change an extension's state");
                }
                self.reload(Some(&ext));
            }
            ExtCommand::Reload(which) => {
                self.first_views_before = true;
                self.reload(which.as_deref());
            }
            ExtCommand::Shortcut { ext, command } => {
                self.pressed(e, &ext);
                self.shortcut(e, &ext, &command);
            }
            ExtCommand::ViewLoad(serial, event) => self.view_load(serial, event),
            ExtCommand::ViewClosed(serial) => {
                if self.popup == Some(serial) {
                    self.close_popup(e);
                } else {
                    self.close_view(serial);
                }
            }
            ExtCommand::TabLoad(id, event) => self.tab_load(e, id, event),
        }
    }

    /// The file name an extension asked for `uri`, taken.
    pub fn download_name(&mut self, uri: &str) -> Option<String> {
        self.download_names.remove(uri)
    }

    pub fn download_finished(&mut self, uri: &str, path: &str) {
        self.fire_all("downloads", "onChanged", &json!([{"id": 0, "url": uri, "filename": {"current": path}, "state": {"current": "complete", "previous": "in_progress"}}]));
    }
}
