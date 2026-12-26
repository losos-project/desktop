//! The window's input, turned into WPE events for a view.

use super::Engine;
use danube_shared::input::Input;
use danube_webkit::{
    ffi::{
        WPE_EVENT_KEYBOARD_KEY_DOWN, WPE_EVENT_KEYBOARD_KEY_UP, WPE_EVENT_POINTER_DOWN,
        WPE_EVENT_POINTER_LEAVE, WPE_EVENT_POINTER_MOVE, WPE_EVENT_POINTER_UP,
        WPE_INPUT_SOURCE_MOUSE, WPE_INPUT_SOURCE_TOUCHPAD, WPE_MODIFIER_POINTER_BUTTON1,
        WPE_MODIFIER_POINTER_BUTTON2, WPE_MODIFIER_POINTER_BUTTON3,
    },
    Event, Pointer, View,
};

impl Engine {
    /// The time of an event now, in milliseconds. It starts again from 0
    /// every 49 days, as an event's 32 bits do on any platform.
    fn time(&self) -> u32 {
        let [a, b, c, d, ..] = self.started.elapsed().as_millis().to_le_bytes();
        u32::from_le_bytes([a, b, c, d])
    }

    /// The pointer where it last was over `view`, moved by a mouse.
    fn mouse<'a>(&self, view: &'a View, modifiers: u32) -> Pointer<'a> {
        Pointer {
            view,
            source: WPE_INPUT_SOURCE_MOUSE,
            time: self.time(),
            modifiers,
            x: self.pointer.0,
            y: self.pointer.1,
        }
    }

    pub(crate) fn input(&mut self, view: &View, input: &Input) {
        let event = match *input {
            Input::Modifiers(m) => {
                self.modifiers = m;
                return;
            }
            Input::Move { x, y } => {
                let (dx, dy) = (x - self.pointer.0, y - self.pointer.1);
                self.pointer = (x, y);
                let mouse = self.mouse(view, self.modifiers | self.buttons);
                Event::pointer_move(WPE_EVENT_POINTER_MOVE, &mouse, dx, dy)
            }
            Input::Leave => {
                let mouse = self.mouse(view, self.modifiers);
                Event::pointer_move(WPE_EVENT_POINTER_LEAVE, &mouse, 0.0, 0.0)
            }
            Input::Button {
                x,
                y,
                button,
                pressed,
            } => {
                self.pointer = (x, y);
                self.button(view, button, pressed)
            }
            Input::Scroll { dx, dy, precise } => {
                let mut pointer = self.mouse(view, self.modifiers);
                if precise {
                    pointer.source = WPE_INPUT_SOURCE_TOUCHPAD;
                }
                Event::scroll(&pointer, dx, dy, precise)
            }
            Input::Key { keyval, pressed } => {
                let kind = if pressed {
                    WPE_EVENT_KEYBOARD_KEY_DOWN
                } else {
                    WPE_EVENT_KEYBOARD_KEY_UP
                };
                let keycode = self.display.keycode(keyval);
                Event::keyboard(kind, view, self.time(), self.modifiers, keycode, keyval)
            }
        };
        view.send(&event);
    }

    /// `button` going down or up where the pointer is.
    fn button(&mut self, view: &View, button: u32, pressed: bool) -> Event {
        let mask = match button {
            1 => WPE_MODIFIER_POINTER_BUTTON1,
            2 => WPE_MODIFIER_POINTER_BUTTON2,
            _ => WPE_MODIFIER_POINTER_BUTTON3,
        };
        if pressed {
            self.buttons |= mask;
        } else {
            self.buttons &= !mask;
        }
        let mouse = self.mouse(view, self.modifiers | self.buttons);
        if pressed {
            let count = view.press_count(mouse.x, mouse.y, button, mouse.time);
            Event::pointer_button(WPE_EVENT_POINTER_DOWN, &mouse, button, count)
        } else {
            Event::pointer_button(WPE_EVENT_POINTER_UP, &mouse, button, 0)
        }
    }
}
