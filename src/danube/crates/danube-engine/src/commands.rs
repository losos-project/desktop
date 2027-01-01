//! What the window asks of the engine, one arm a command.

use super::{emit, runtime, Engine};
use danube_shared::{Command, Event, TabId};
use danube_webkit::WebView;

mod window;

impl Engine {
    pub(super) fn handle(&mut self, command: Command) {
        match command {
            Command::NewTab { uri, activate } => {
                let id = self.open(uri.as_deref(), None);
                if activate {
                    self.activate(id);
                }
            }
            Command::Activate(id) => self.activate(id),
            Command::Close(id) => self.close(id),
            Command::Back(id) => self.page(id).map_or((), WebView::go_back),
            Command::Forward(id) => self.page(id).map_or((), WebView::go_forward),
            Command::Reload(id) => self.page(id).map_or((), WebView::reload),
            Command::Stop(id) => self.page(id).map_or((), WebView::stop_loading),
            Command::Load(id, uri) => self.page(id).map_or((), |page| page.load_uri(&uri)),
            Command::CopyAddress(id) => {
                if let Some(uri) = self.page(id).map(WebView::uri).filter(|u| !u.is_empty()) {
                    emit(Event::Copied(uri));
                }
            }
            Command::Resize {
                width,
                height,
                scale,
            } => {
                self.resize((width.max(1), height.max(1), scale));
            }
            Command::Focus(focused) => self.focus_window(focused),
            Command::Shown(shown) => self.show(shown),
            Command::Input(id, inputs) => {
                if let Some(view) = self.view(id) {
                    for input in &inputs {
                        self.input(&view, input);
                    }
                }
            }
            Command::Paste(id, text) => self.paste(id, &text),
            Command::Permission {
                id,
                allow,
                remember,
            } => self.permission(id, allow, remember),
            Command::KeyPin(id, pin) => {
                if let Some(asking) = self.keys.get(&id) {
                    let _ = asking.pins.try_send(pin.0);
                }
            }
            Command::KeyCancel(id) => {
                if let Some(asking) = self.keys.get(&id) {
                    let _ = asking.cancel.try_send(());
                }
            }
            Command::KeyStatus(id, status) => emit(Event::KeyStatus(id, status)),
            Command::KeyDone(id, answer) => {
                if let Some(asking) = self.keys.remove(&id) {
                    asking.reply.value(&answer);
                }
                emit(Event::KeyDone(id));
            }
            Command::Extensions(command) => {
                runtime::with(self, |rt, e| rt.command(e, command));
            }
            Command::Download(command) => self.download(command),
            Command::Bookmark(id) => {
                let Some(page) = self.page(id) else { return };
                let changed = self
                    .library
                    .borrow_mut()
                    .toggle_bookmark(&page.uri(), &page.title());
                if changed {
                    self.library_changed();
                }
            }
            Command::ClearHistory => {
                self.library.borrow_mut().clear_history();
                self.library_changed();
            }
            Command::ShowFind => emit(Event::ShowFind),
            Command::Find(id, text) => self.find(id, &text),
            Command::FindAgain(id, forward) => self.find_again(id, forward),
            Command::Quit => {
                if let Some(rt) = &mut self.extensions {
                    rt.flush_storage();
                }
                self.main_loop.quit();
            }
        }
    }

    /// The person answered permission request `id`.
    fn permission(&mut self, id: u64, allow: bool, remember: bool) {
        if let Some((request, host, kind)) = self.pending.remove(&id) {
            if remember {
                self.permissions.set(&host, kind, allow);
            }
            if allow {
                request.allow();
            } else {
                request.deny();
            }
        }
        emit(Event::PermissionDone(id));
    }

    /// Searches the page for `text`; an empty one ends the search.
    fn find(&self, id: TabId, text: &str) {
        let Some(page) = self.page(id) else { return };
        let finder = page.find_controller();
        if text.is_empty() {
            finder.finish();
        } else {
            finder.search(text);
        }
    }

    /// Goes to the next match, or back to the one before.
    fn find_again(&self, id: TabId, forward: bool) {
        let Some(page) = self.page(id) else { return };
        let finder = page.find_controller();
        if forward {
            finder.next();
        } else {
            finder.previous();
        }
    }
}
