//! What the window asks of the engine, one arm a command.

use super::{emit, runtime, Engine};
use crate::ffi::WPE_MODIFIER_KEYBOARD_CONTROL;
use crate::input::Input;
use crate::shared::{Command, Event};
use crate::webkit::WebView;

/// Pause and resume a hidden page's animations and media, keeping the
/// ones paused here under a symbol of their own, so that only those
/// resume. In the page's own world: an isolated one keeps no globals from
/// one evaluation to the next.
const PAUSE: &str = "document[Symbol.for('danube.held')] = [...document.getAnimations(), ...document.querySelectorAll('video, audio')]
    .filter(m => m instanceof Animation ? m.playState === 'running' : !m.paused);
for (const m of document[Symbol.for('danube.held')]) m.pause();";
const RESUME: &str = "for (const m of document[Symbol.for('danube.held')] ?? []) m.play();
delete document[Symbol.for('danube.held')];";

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
                let width = width.max(1);
                let height = height.max(1);
                if self.size != (width, height, scale) {
                    self.size = (width, height, scale);
                    for entry in &self.tabs {
                        self.fit(&entry.view);
                    }
                }
            }
            Command::Focus(focused) => {
                self.focused = focused;
                if let Some(view) = self.active.and_then(|id| self.view(id)) {
                    self.set_focus(&view, focused);
                }
            }
            Command::Shown(shown) => {
                self.shown = shown;
                let Some(entry) = self.active.and_then(|id| self.entry(id)) else {
                    return;
                };
                entry.view.set_visible(shown);
                // Hidden, WebKit stops painting the page and slows its
                // timers, but its compositor keeps running CSS animations
                // and videos keep playing; those are paused by hand, and
                // only those resume.
                let script = if shown { RESUME } else { PAUSE };
                entry.page.evaluate(script, None, None);
            }
            Command::Input(id, inputs) => {
                if let Some(view) = self.view(id) {
                    for input in inputs {
                        self.input(&view, input);
                    }
                }
            }
            Command::Paste(id, text) => {
                *self.pasted.borrow_mut() = Some(text.clone());
                self.display.clipboard().set_text(&text);
                if let Some(view) = self.view(id) {
                    let held = self.modifiers;
                    self.modifiers = WPE_MODIFIER_KEYBOARD_CONTROL;
                    self.input(
                        &view,
                        Input::Key {
                            keyval: 'v' as u32,
                            pressed: true,
                        },
                    );
                    self.input(
                        &view,
                        Input::Key {
                            keyval: 'v' as u32,
                            pressed: false,
                        },
                    );
                    self.modifiers = held;
                }
            }
            Command::Permission {
                id,
                allow,
                remember,
            } => {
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
            Command::Load(id, uri) => self.page(id).map_or((), |page| page.load_uri(&uri)),
            Command::Bookmark(id) => {
                let Some(page) = self.page(id) else { return };
                let changed = self.library.borrow_mut().toggle_bookmark(&page.uri(), &page.title());
                if changed {
                    self.library_changed();
                }
            }
            Command::ClearHistory => {
                self.library.borrow_mut().clear_history();
                self.library_changed();
            }
            Command::ShowFind => emit(Event::ShowFind),
            Command::Find(id, text) => {
                if let Some(page) = self.page(id) {
                    let finder = page.find_controller();
                    if text.is_empty() {
                        finder.finish();
                    } else {
                        finder.search(&text);
                    }
                }
            }
            Command::FindAgain(id, forward) => {
                if let Some(page) = self.page(id) {
                    let finder = page.find_controller();
                    if forward {
                        finder.next();
                    } else {
                        finder.previous();
                    }
                }
            }
            Command::Quit => {
                if let Some(rt) = &mut self.extensions {
                    rt.flush_storage();
                }
                self.main_loop.quit()
            }
        }
    }
}
