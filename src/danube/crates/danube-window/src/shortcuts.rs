//! Browser shortcuts, taken before the page sees the keys.

use gpui::{App, Context, Focusable as _, Keystroke, Window};
use losos_words::t;

use super::chord::Chord;
use super::BrowserWindow;
use danube_shared::{Command, ExtCommand};

impl BrowserWindow {
    /// The extensions' shortcuts that `keystroke` presses.
    fn extension_shortcuts(&self, keystroke: &Keystroke) -> Vec<Command> {
        if self.captive {
            return Vec::new();
        }
        self.state
            .extensions
            .iter()
            .filter(|ext| ext.enabled)
            .flat_map(|ext| ext.commands.iter().map(move |command| (ext, command)))
            .filter(|(_, command)| {
                command
                    .key
                    .as_deref()
                    .and_then(Chord::parse)
                    .is_some_and(|shortcut| shortcut.is(keystroke))
            })
            .map(|(ext, command)| {
                Command::Extensions(ExtCommand::Shortcut {
                    ext: ext.id.clone(),
                    command: command.name.clone(),
                })
            })
            .collect()
    }

    /// Takes the keystroke if it is one of the window's; `true` when it
    /// did, so the page never sees it.
    fn shortcut(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (ctrl, plain, alt) = (
            |key| Chord::new(true, false, false, key),
            |key| Chord::new(false, false, false, key),
            |key| Chord::new(false, false, true, key),
        );
        // Not in the security key's PIN field: what is typed there is
        // the person's, and no extension may see or take it.
        let fired = if self.pin_field_focused(window, cx) {
            Vec::new()
        } else {
            self.extension_shortcuts(keystroke)
        };
        if !fired.is_empty() {
            for command in fired {
                self.send(command);
            }
            return true;
        }
        let key = |chord: Chord| chord.is(keystroke);
        if self.state.popup.is_some() && !self.captive && key(plain("escape")) {
            self.send(Command::Extensions(ExtCommand::ClosePopup));
        } else if key(ctrl("l")) || key(alt("d")) {
            self.open_palette();
        } else if !self.captive && key(ctrl("t")) {
            // The new tab is empty, and the palette is where its address
            // is typed.
            self.send(Command::NewTab {
                uri: None,
                activate: true,
            });
            self.open_palette();
        } else if self.find.is_some() && key(plain("escape")) {
            self.close_find(window, cx);
        } else if self.find_field_focused(window, cx) && keystroke.key == "enter" {
            self.find_again(!keystroke.modifiers.shift, cx);
        } else if self.pin_field_focused(window, cx) && key(plain("enter")) {
            self.submit_pin(cx);
        } else {
            return self.tab_shortcut(keystroke, window, cx);
        }
        true
    }

    /// The shortcuts that act on the front tab.
    fn tab_shortcut(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self
            .state
            .active
            .and_then(|id| self.state.tabs.iter().find(|t| t.id == id))
            .cloned()
        else {
            return false;
        };
        let key = |control, shift, alt, name| Chord::new(control, shift, alt, name).is(keystroke);
        let id = tab.id;
        if !self.captive && key(true, false, false, "w") {
            self.send(Command::Close(id));
        } else if key(true, false, false, "f") {
            self.open_find(window, cx);
        } else if !self.captive && key(true, false, false, "d") {
            let marked = self.state.bookmarks.iter().any(|b| b.uri == tab.uri);
            self.send(Command::Bookmark(id));
            let said = if marked {
                t!("Bookmark removed")
            } else {
                t!("Bookmarked")
            };
            mcsapi_components_gpui::toast(cx, said, Some(tab.label().into()));
        } else if key(true, false, false, "r") || key(false, false, false, "f5") {
            self.send(Command::Reload(id));
        } else if key(false, false, true, "left") {
            self.send(Command::Back(id));
        } else if key(false, false, true, "right") {
            self.send(Command::Forward(id));
        } else if !self.captive && (key(true, false, false, "tab") || key(true, true, false, "tab"))
        {
            let forward = !keystroke.modifiers.shift;
            if let Some(next) = crate::derisk::neighbour(&self.state.tabs, id, forward) {
                self.send(Command::Activate(next));
            }
        } else {
            return false;
        }
        true
    }

    /// Looks at every keystroke before the focused field's own bindings
    /// do, and takes the window's shortcuts: such a keystroke is not the
    /// page's.
    pub fn intercept(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input.borrow_mut().consume(None);
        if self.shortcut(keystroke, window, cx) {
            self.input.borrow_mut().consume(Some(keystroke.clone()));
            cx.stop_propagation();
        }
    }

    fn find_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.find
            .as_ref()
            .is_some_and(|bar| bar.input.read(cx).focus_handle(cx).is_focused(window))
    }

    fn pin_field_focused(&self, window: &Window, cx: &App) -> bool {
        !self.state.keys.is_empty() && self.key_pin.read(cx).focus_handle(cx).is_focused(window)
    }
}
