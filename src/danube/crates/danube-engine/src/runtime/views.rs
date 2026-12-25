//! The hidden web views an extension's own pages run in: its background,
//! popup and offscreen document.

use tracing::{debug, trace, warn};

use super::enter::message;
use super::{with, Kind, Reply, Runtime, WebView};
use crate::{emit, later, runtime::context::Origin, try_with};
use danube_extensions::{manifest::Manifest, pattern::Pattern};
use danube_shared::{Command, Event, ExtCommand};
use danube_webkit::{
    ffi::{WEBKIT_LOAD_FINISHED, WEBKIT_LOAD_STARTED},
    Frames, UserContentManager, UserScript, View,
};

/// A hidden web view of an extension's: its background, popup or
/// offscreen document.
pub(super) struct ExtView {
    pub(super) serial: u64,
    pub(super) ext: String,
    pub(super) kind: Kind,
    pub(super) page: WebView,
    pub(super) view: View,
    /// chrome.offscreen.createDocument's answer, owed once the page loads.
    pub(super) waiting: Option<Reply>,
}

/// An extension's sandboxed pages as WebKit URL patterns.
pub(super) fn sandboxed(id: &str, manifest: &Manifest) -> Vec<String> {
    (manifest.sandbox_pages.iter())
        .map(|page| format!("chrome-extension://{id}/{}", page.trim_start_matches('/')))
        .collect()
}

impl Runtime {
    /// A hidden web view loading `url` for extension `id`; its serial.
    pub(super) fn open_view(&mut self, id: &str, kind: Kind, url: &str) -> u64 {
        let serial = self.next_view;
        self.next_view += 1;
        let Some(loaded) = self.loaded(id) else {
            return serial;
        };
        let content = UserContentManager::new();
        content.register_message_handler("danube", None, move |text, reply| {
            message(Origin::View(serial), text, reply);
        });
        let api = self.api_source(loaded, kind);
        let origin = vec![format!("chrome-extension://{id}/*")];
        let sandboxed = sandboxed(id, &loaded.manifest);
        content.add_script(&UserScript::new(
            &api,
            Frames::All,
            true,
            None,
            &origin,
            &sandboxed,
        ));
        let page = WebView::new(&self.display, &self.session, &self.settings, &content);
        // Its host permissions, without CORS: that is what they are for.
        page.set_cors_allowlist(&Pattern::for_webkit(&loaded.manifest.host_permissions));
        let ext = id.to_owned();
        page.on_load_changed(move |_, event| {
            if try_with(|e| with(e, |rt, _| rt.view_load(serial, event))).is_none() {
                later(Command::Extensions(ExtCommand::ViewLoad(serial, event)));
            }
        });
        page.on_close(move |_| later(Command::Extensions(ExtCommand::ViewClosed(serial))));
        let name = ext.clone();
        page.on_web_process_terminated(move |_| {
            warn!(extension = %name, kind = kind.name(), "an extension's web process ended");
        });
        // An extension page may use the clipboard (a password manager
        // copies passwords); the rest stays denied, as a page it has no
        // person to ask.
        page.on_permission_request(|_, request| {
            if request.type_name().contains("Clipboard") {
                request.allow();
            } else {
                request.deny();
            }
            true
        });
        page.on_create(|_| None);
        let view = page.view();
        view.set_visible(false);
        page.load_uri(url);
        debug!(extension = %ext, kind = kind.name(), serial, url, "opened an extension view");
        self.views.push(ExtView {
            serial,
            ext,
            kind,
            page,
            view,
            waiting: None,
        });
        serial
    }

    pub(super) fn close_view(&mut self, serial: u64) {
        let Some(at) = self.views.iter().position(|v| v.serial == serial) else {
            return;
        };
        let view = self.views.remove(at);
        if let Some(reply) = view.waiting {
            reply.error("the document was closed");
        }
        self.drop_contexts(|c| c.view == Some(serial));
        if let Some(loaded) = self.loaded_mut(&view.ext) {
            if loaded.background == Some(serial) {
                loaded.background = None;
            }
            if loaded.offscreen == Some(serial) {
                loaded.offscreen = None;
            }
        }
        if self.popup == Some(serial) {
            self.popup = None;
            emit(Event::PopupClosed);
        }
    }

    /// A load event in extension view `serial`.
    pub(super) fn view_load(&mut self, serial: u64, event: u32) {
        trace!(serial, event, "an extension view's load changed");
        if event == WEBKIT_LOAD_STARTED {
            self.drop_contexts(|c| c.view == Some(serial));
        } else if event == WEBKIT_LOAD_FINISHED {
            let waiting = self
                .views
                .iter_mut()
                .find(|v| v.serial == serial)
                .and_then(|v| v.waiting.take());
            if let Some(reply) = waiting {
                reply.value("null");
            }
            // A background page without the `ready` call (an older api.js,
            // or a page that never finished loading its scripts) counts as
            // ready once loaded, so nothing waits forever.
            let background = self
                .views
                .iter()
                .find(|v| v.serial == serial)
                .filter(|v| v.kind == Kind::Background)
                .map(|v| v.ext.clone());
            if let Some(ext) = background {
                if self.loaded(&ext).is_some_and(|l| !l.ready) {
                    self.background_ready(&ext);
                    self.first_run(&ext);
                }
            }
        }
    }

    /// A URL as an extension gives it: its own file by path, or absolute.
    pub(super) fn absolute(&self, ext: &str, url: &str) -> String {
        if url.contains("://")
            || url.starts_with("about:")
            || url.starts_with("data:")
            || url.starts_with("blob:")
        {
            url.to_owned()
        } else {
            format!("chrome-extension://{ext}/{}", url.trim_start_matches('/'))
        }
    }
}
