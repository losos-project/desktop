//! The input over the page, which goes back to `WebKit`.

use gpui::{point, px, size, App, Bounds, Keystroke, MouseButton, Pixels, Point, ScrollWheelEvent};

use crate::input::{Input, Keys, Pointer};
use danube_shared::{Command, Commands, ExtCommand, TabId};

/// What the page's listeners share with the window: where the page and an
/// open extension popup are, and the pointer and keys over them.
pub struct PageInput {
    commands: Commands,
    tab: Option<TabId>,
    popup: bool,
    page: Bounds<Pixels>,
    popup_bounds: Bounds<Pixels>,
    size: Option<(i32, i32, f64)>,
    pointer: Pointer,
    popup_pointer: Pointer,
    keys: Keys,
    over: bool,
    consumed: Option<Keystroke>,
}

impl PageInput {
    pub fn new(commands: Commands) -> Self {
        let nowhere = Bounds::new(point(px(0.0), px(0.0)), size(px(0.0), px(0.0)));
        Self {
            commands,
            tab: None,
            popup: false,
            page: nowhere,
            popup_bounds: nowhere,
            size: None,
            pointer: Pointer::default(),
            popup_pointer: Pointer::default(),
            keys: Keys::default(),
            over: false,
            consumed: None,
        }
    }

    /// The tab the page shows and whether a popup is over it.
    pub fn show(&mut self, tab: Option<TabId>, popup: bool) {
        self.tab = tab;
        self.popup = popup;
    }

    /// The pointer is over the page itself, for its link line.
    pub fn is_over(&self) -> bool {
        self.over && !self.popup
    }

    /// The page area is now `bounds`; `WebKit` is told when its size changed.
    pub fn layout(&mut self, bounds: Bounds<Pixels>, scale: f32) {
        self.page = bounds;
        let whole = |side: Pixels| i32::try_from(u32::from(side.round())).unwrap_or(i32::MAX);
        let size = (
            whole(bounds.size.width),
            whole(bounds.size.height),
            f64::from(scale),
        );
        if self.size != Some(size) {
            self.size = Some(size);
            self.commands.send(Command::Resize {
                width: size.0,
                height: size.1,
                scale: size.2,
            });
        }
    }

    /// Where the open popup is drawn.
    pub fn layout_popup(&mut self, bounds: Bounds<Pixels>) {
        self.popup_bounds = bounds;
    }

    /// `inputs` to the popup while one is open, else the page.
    fn send(&self, inputs: Vec<Input>) {
        if inputs.is_empty() {
            return;
        }
        if self.popup {
            self.commands
                .send(Command::Extensions(ExtCommand::PopupInput(inputs)));
        } else if let Some(tab) = self.tab {
            self.commands.send(Command::Input(tab, inputs));
        }
    }

    fn view(&mut self) -> (&mut Pointer, Bounds<Pixels>) {
        if self.popup {
            (&mut self.popup_pointer, self.popup_bounds)
        } else {
            (&mut self.pointer, self.page)
        }
    }

    /// The pointer moved; `true` when it came onto or left the page.
    pub fn moved(&mut self, at: Point<Pixels>) -> bool {
        let (pointer, bounds) = self.view();
        let inputs = pointer.moved(bounds, at);
        self.send(inputs);
        let over = self.page.contains(&at);
        std::mem::replace(&mut self.over, over) != over
    }

    /// A button went down or up; `true` when the page takes the keyboard
    /// for it. A press elsewhere than an open popup closes the popup.
    pub fn button(
        &mut self,
        e: (MouseButton, bool, Point<Pixels>, gpui::Modifiers),
        hovered: bool,
    ) -> bool {
        let (button, pressed, at, modifiers) = e;
        if pressed && !hovered {
            return false;
        }
        if pressed && self.popup && !self.popup_bounds.contains(&at) {
            self.commands
                .send(Command::Extensions(ExtCommand::ClosePopup));
            return false;
        }
        let (pointer, bounds) = self.view();
        let inputs = pointer.button(bounds, button, pressed, at, modifiers);
        let taken = inputs.is_some();
        self.send(inputs.unwrap_or_default());
        taken && pressed
    }

    /// The wheel turned at `at`: it counts over the view, or while a button
    /// pressed on it is held.
    pub fn scrolled(&mut self, e: &ScrollWheelEvent) {
        let (pointer, bounds) = self.view();
        if bounds.contains(&e.position) || pointer.is_dragging() {
            self.send(vec![Pointer::scrolled(&e.delta)]);
        }
    }

    /// The window took this keystroke as a shortcut, or none; the page
    /// does not get a keystroke the window took.
    pub fn consume(&mut self, keystroke: Option<Keystroke>) {
        self.consumed = keystroke;
    }

    /// A key went down with the page focused. Ctrl+V pastes the
    /// desktop's clipboard, which `WebKit`'s own does not see.
    pub fn key_down(&mut self, keystroke: &Keystroke, cx: &App) {
        if self.consumed.as_ref() == Some(keystroke) {
            return;
        }
        let ctrl = keystroke.modifiers.control && !keystroke.modifiers.alt;
        if ctrl && keystroke.key == "v" {
            let text = cx.read_from_clipboard().and_then(|item| item.text());
            match (self.popup, self.tab, text) {
                // The popup has no paste command of its own: Ctrl+V has
                // WebKit read the clipboard itself.
                (true, ..) => self.send(Input::ctrl_key('v')),
                (false, Some(tab), Some(text)) => {
                    self.commands.send(Command::Paste(tab, text));
                }
                _ => {}
            }
            return;
        }
        let inputs = self.keys.pressed(keystroke);
        self.send(inputs);
    }

    pub fn key_up(&mut self, keystroke: &Keystroke) {
        let inputs = self.keys.released(keystroke);
        self.send(inputs);
    }

    pub fn modifiers_changed(&mut self, modifiers: gpui::Modifiers) {
        self.send(vec![Keys::modifiers(modifiers)]);
    }
}
