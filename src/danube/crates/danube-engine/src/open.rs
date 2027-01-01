//! Opening a tab: its page, and what the engine does with its signals.

use std::rc::Rc;

use tracing::{debug, warn};

use super::keys::security_key;
use super::policy::decide;
use super::report::{frame, library_event, refresh};
use super::{emit, later, runtime, try_with, Committed, Engine, Entry, TabChange};
use danube_shared::{config, Command, Event, ExtCommand, Tab, TabId};
use danube_webkit::{
    ffi::{WEBKIT_LOAD_COMMITTED, WEBKIT_LOAD_FINISHED, WEBKIT_LOAD_STARTED},
    Frames, UserContentManager, UserScript, WebView,
};

impl Engine {
    /// Opens a tab, loading `uri` (the home page when `None`), or, with
    /// `related`, the view WebKit asked for to open a popup in; that one
    /// loads by itself.
    pub(crate) fn open(&mut self, uri: Option<&str>, related: Option<&WebView>) -> TabId {
        let id = self.next_tab;
        self.next_tab += 1;
        let content = UserContentManager::new();
        if let Some(filters) = &self.filters {
            filters.borrow_mut().attach(id, &content);
        }
        Self::offer_keys(&content, id);
        let page = match related {
            // A popup shares its opener's process, display and session.
            Some(related) => WebView::related(related, &self.settings, &content),
            None => WebView::new(&self.display, &self.session, &self.settings, &content),
        };
        let committed = Rc::new(Committed::default());
        self.watch_loads(&page, id, &committed);
        self.watch_requests(&page, id, &committed);
        Self::watch_popups(&page, id);
        let finder = page.find_controller();
        finder.on_found(move |count| emit(Event::Found(id, Some(count))));
        finder.on_not_found(move || emit(Event::Found(id, None)));
        page.set_muted(self.muted);
        let view = page.view();
        view.on_buffer_rendered(move |_, buffer| frame(buffer, id));
        view.set_visible(false);
        self.fit(&view);
        self.tabs.push(Entry {
            id,
            page,
            view,
            content,
            committed,
        });
        emit(Event::Opened(Tab {
            id,
            ..Tab::default()
        }));
        // The extensions' scripts go in before the first load.
        runtime::notify(self, TabChange::Opened(id));
        if related.is_none() {
            let uri = uri.unwrap_or(&self.home);
            if let Some(page) = self.page(id) {
                page.load_uri(uri);
            }
        }
        id
    }

    /// Lets the pages of tab `id` ask for security keys, from the top frame
    /// only (danube-webauthn).
    fn offer_keys(content: &UserContentManager, id: TabId) {
        content.add_script(&UserScript::new(
            danube_webauthn::PAGE_SCRIPT,
            Frames::Top,
            true,
            None,
            &[],
            &[],
        ));
        content.add_script(&UserScript::new(
            danube_webauthn::BRIDGE_SCRIPT,
            Frames::Top,
            true,
            Some(danube_webauthn::WORLD),
            &[],
            &[],
        ));
        content.register_message_handler(
            danube_webauthn::HANDLER,
            Some(danube_webauthn::WORLD),
            move |text, reply| {
                security_key(id, &text, reply);
            },
        );
    }

    /// Tells the window, the history and the extensions how a load goes.
    fn watch_loads(&self, page: &WebView, id: TabId, committed: &Rc<Committed>) {
        for property in ["title", "uri", "estimated-load-progress", "is-loading"] {
            page.on_notify(property, move |page| {
                emit(Event::Changed(refresh(page, id)));
            });
        }
        let library = self.library.clone();
        page.on_notify("title", move |page| {
            if library.borrow_mut().retitle(&page.uri(), &page.title()) {
                library_event(&library.borrow());
            }
        });
        let library = self.library.clone();
        let commits = committed.clone();
        page.on_load_changed(move |page, event| {
            debug!(tab = id, event, "load changed");
            if event == WEBKIT_LOAD_COMMITTED {
                commits.note(&page.uri(), page.main_resource_uri().as_deref());
            }
            if event == WEBKIT_LOAD_STARTED {
                emit(Event::LoadStarted(id));
                // The page that asked for a key is going.
                try_with(|e| e.stop_keys(id, None));
            }
            if event == WEBKIT_LOAD_FINISHED
                && library.borrow_mut().visit(&page.uri(), &page.title())
            {
                library_event(&library.borrow());
            }
            emit(Event::Changed(refresh(page, id)));
            // The extensions hear of it now, or once the engine is free.
            if try_with(|e| runtime::with(e, |rt, e| rt.tab_load(e, id, event))).is_none() {
                later(Command::Extensions(ExtCommand::TabLoad(id, event)));
            }
        });
        page.on_load_failed(move |_, uri, error| {
            warn!(tab = id, host = %config::host(&uri), "a load failed");
            emit(Event::LoadFailed {
                tab: id,
                uri,
                error,
            });
        });
        page.on_web_process_terminated(move |_| {
            warn!(tab = id, "a web process ended");
            emit(Event::Crashed(id));
        });
    }

    /// The windows a page opens become tabs, and one that closes itself is
    /// closed.
    fn watch_popups(page: &WebView, id: TabId) {
        page.on_create(move |_| {
            try_with(|e| {
                let related = e.page(id)?.clone();
                let new = e.open(None, Some(&related));
                e.page(new).cloned()
            })
            .flatten()
        });
        page.on_ready_to_show(move |_| {
            if try_with(|e| e.activate(id)).is_none() {
                later(Command::Activate(id));
            }
        });
        page.on_close(move |_| later(Command::Close(id)));
    }

    /// Answers what a page asks for: where it goes, a permission, a file to
    /// upload, a notification.
    fn watch_requests(&self, page: &WebView, id: TabId, committed: &Rc<Committed>) {
        page.on_decide_policy(|_, decision, kind| decide(decision, kind));
        let running = committed.clone();
        page.on_permission_request(move |page, request| Engine::ask(page, &running, &request, id));
        page.on_mouse_target_changed(|_, result| emit(Event::HoveredLink(result.link_uri())));
        let chooser = self.chooser.clone();
        page.on_run_file_chooser(move |_, request| {
            chooser
                .try_borrow_mut()
                .is_ok_and(|mut chooser| chooser.open(request))
        });
        let notes = self.notifier.clone();
        let running = committed.clone();
        page.on_show_notification(move |page, notification| {
            let Ok(mut notes) = notes.try_borrow_mut() else {
                return false;
            };
            // The site that shows it is the one whose page runs, not one
            // that is only loading.
            let Some(uri) = running.address(&page.uri()) else {
                return false;
            };
            notes.show_site(
                notification,
                id,
                &config::host(&uri),
                config::origin(&uri).as_deref(),
            );
            true
        });
    }
}
