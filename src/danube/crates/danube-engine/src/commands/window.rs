//! What the window's own state asks of the pages: their size, the keyboard,
//! whether they are on screen, and what is pasted into them.

use super::super::Engine;
use danube_shared::{input::Input, TabId};
use danube_webkit::ffi::WPE_MODIFIER_KEYBOARD_CONTROL;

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
    /// Fits every tab to the page area's new width, height and scale.
    pub(super) fn resize(&mut self, size: (i32, i32, f64)) {
        if self.size != size {
            self.size = size;
            for entry in &self.tabs {
                self.fit(&entry.view);
            }
        }
    }

    /// The window gained or lost the keyboard.
    pub(super) fn focus_window(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(view) = self.active.and_then(|id| self.view(id)) {
            Self::set_focus(&view, focused);
        }
    }

    /// The active tab came on screen, or went off it.
    pub(super) fn show(&mut self, shown: bool) {
        self.shown = shown;
        let Some(entry) = self.active.and_then(|id| self.entry(id)) else {
            return;
        };
        entry.view.set_visible(shown);
        // Hidden, WebKit stops painting the page and slows its timers, but
        // its compositor keeps running CSS animations and videos keep
        // playing; those are paused by hand, and only those resume.
        let script = if shown { RESUME } else { PAUSE };
        entry.page.evaluate(script, None, None);
    }

    /// Puts `text` on WebKit's clipboard, then presses Ctrl+V in the page.
    pub(super) fn paste(&mut self, id: TabId, text: &str) {
        *self.pasted.borrow_mut() = Some(text.to_owned());
        self.display.clipboard().set_text(text);
        let Some(view) = self.view(id) else { return };
        let held = self.modifiers;
        self.modifiers = WPE_MODIFIER_KEYBOARD_CONTROL;
        for pressed in [true, false] {
            let keyval = u32::from('v');
            self.input(&view, &Input::Key { keyval, pressed });
        }
        self.modifiers = held;
    }
}
