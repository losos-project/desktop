//! What `WebKit` tells the window, taken in whenever it wakes the window.

use crossbeam_channel::TryRecvError;
use gpui::{ClipboardItem, Context, Window};
use losos_words::t;
use mcsapi_components_gpui::toast;

use super::BrowserWindow;
use danube_shared::Event;

impl BrowserWindow {
    /// Takes everything `WebKit` sent since the last time, and closes the
    /// window when `WebKit` is gone.
    pub fn drain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;
        loop {
            match self.events.try_recv() {
                Ok(Event::Quit) | Err(TryRecvError::Disconnected) => {
                    window.remove_window();
                    return;
                }
                Ok(Event::Copied(text)) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                Ok(Event::Notice(text)) => toast(cx, text, None),
                Ok(Event::ShowFind) => self.open_find(window, cx),
                Ok(Event::LoadStarted(id)) => {
                    self.find_reloaded(id);
                    changed |= self.state.apply(Event::LoadStarted(id));
                }
                Ok(event) => changed |= self.state.apply(event),
                Err(TryRecvError::Empty) => break,
            }
        }
        for image in self.state.retired.drain(..) {
            cx.drop_image(image, Some(window));
        }
        changed |= self.sync_title(window);
        if self.state.keys.is_empty() {
            self.key_pin.update(cx, |pin, cx| pin.set_text("", cx));
        }
        self.sync_find(cx);
        if changed || self.derisk_behind {
            self.tell_derisk();
        }
        cx.notify();
    }

    /// The window's title names the front tab; set when it changes, and
    /// derisk's menus told with it.
    fn sync_title(&mut self, window: &mut Window) -> bool {
        let title = if self.captive {
            t!("Sign in to network").to_owned()
        } else {
            match self
                .state
                .active
                .and_then(|id| self.state.tabs.iter().find(|t| t.id == id))
            {
                Some(tab) => format!("{} — Danube", tab.label()),
                None => "Danube".to_owned(),
            }
        };
        if title == self.state.title {
            return false;
        }
        window.set_window_title(&title);
        self.state.title = title;
        true
    }
}
