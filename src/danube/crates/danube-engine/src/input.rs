//! The window's input, turned into WPE events for a view.

use super::Engine;
use danube_shared::input::Input;
use danube_webkit::{
    self,
    ffi::{
        WPE_EVENT_KEYBOARD_KEY_DOWN, WPE_EVENT_KEYBOARD_KEY_UP, WPE_EVENT_POINTER_DOWN,
        WPE_EVENT_POINTER_LEAVE, WPE_EVENT_POINTER_MOVE, WPE_EVENT_POINTER_UP,
        WPE_INPUT_SOURCE_MOUSE, WPE_INPUT_SOURCE_TOUCHPAD, WPE_MODIFIER_POINTER_BUTTON1,
        WPE_MODIFIER_POINTER_BUTTON2, WPE_MODIFIER_POINTER_BUTTON3,
    },
    View,
};

impl Engine {
    fn time(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    pub(crate) fn input(&mut self, view: &View, input: Input) {
        let time = self.time();
        let event = match input {
            Input::Modifiers(m) => {
                self.modifiers = m;
                return;
            }
            Input::Move { x, y } => {
                let (dx, dy) = (x - self.pointer.0, y - self.pointer.1);
                self.pointer = (x, y);
                danube_webkit::Event::pointer_move(
                    WPE_EVENT_POINTER_MOVE,
                    view,
                    WPE_INPUT_SOURCE_MOUSE,
                    time,
                    self.modifiers | self.buttons,
                    x,
                    y,
                    dx,
                    dy,
                )
            }
            Input::Leave => danube_webkit::Event::pointer_move(
                WPE_EVENT_POINTER_LEAVE,
                view,
                WPE_INPUT_SOURCE_MOUSE,
                time,
                self.modifiers,
                self.pointer.0,
                self.pointer.1,
                0.0,
                0.0,
            ),
            Input::Button {
                x,
                y,
                button,
                pressed,
            } => {
                self.pointer = (x, y);
                let mask = match button {
                    1 => WPE_MODIFIER_POINTER_BUTTON1,
                    2 => WPE_MODIFIER_POINTER_BUTTON2,
                    _ => WPE_MODIFIER_POINTER_BUTTON3,
                };
                let (kind, count) = if pressed {
                    self.buttons |= mask;
                    (WPE_EVENT_POINTER_DOWN, view.press_count(x, y, button, time))
                } else {
                    self.buttons &= !mask;
                    (WPE_EVENT_POINTER_UP, 0)
                };
                danube_webkit::Event::pointer_button(
                    kind,
                    view,
                    WPE_INPUT_SOURCE_MOUSE,
                    time,
                    self.modifiers | self.buttons,
                    button,
                    x,
                    y,
                    count,
                )
            }
            Input::Scroll { dx, dy, precise } => {
                let (x, y) = self.pointer;
                let source = if precise {
                    WPE_INPUT_SOURCE_TOUCHPAD
                } else {
                    WPE_INPUT_SOURCE_MOUSE
                };
                danube_webkit::Event::scroll(
                    view,
                    source,
                    time,
                    self.modifiers,
                    dx,
                    dy,
                    precise,
                    x,
                    y,
                )
            }
            Input::Key { keyval, pressed } => {
                let kind = if pressed {
                    WPE_EVENT_KEYBOARD_KEY_DOWN
                } else {
                    WPE_EVENT_KEYBOARD_KEY_UP
                };
                let keycode = self.display.keycode(keyval);
                danube_webkit::Event::keyboard(kind, view, time, self.modifiers, keycode, keyval)
            }
        };
        view.send(&event);
    }
}
