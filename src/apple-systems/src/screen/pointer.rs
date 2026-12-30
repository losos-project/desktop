//! The mouse as a finger: down with its left button, and on the screen
//! until that is let go.

use num_traits::ToPrimitive as _;
use smithay_client_toolkit::{
    reexports::client::{Connection, QueueHandle, protocol::wl_pointer::WlPointer},
    seat::pointer::{BTN_LEFT, PointerEvent, PointerEventKind, PointerHandler},
};

use super::{Screen, draw::Fit};
use crate::panel::{Input, Touch};

impl Screen {
    /// Where on the system's screen a place in the window is, from 0 to 1.
    fn place(&self, (x, y): (f64, f64)) -> (f32, f32) {
        let (width, height) = self.shown.size();
        let (width, height) = (width.max(1), height.max(1));
        let fit = Fit::of((width, height), self.size);
        let along = |at: f64, window: u32, (canvas, before): (usize, usize), picture: usize| {
            let number = |number: usize| number.to_f64().unwrap_or(1.0);
            let at = at / f64::from(window.max(1)) * number(canvas) - number(before);
            (at / number(picture))
                .clamp(0.0, 1.0)
                .to_f32()
                .unwrap_or(0.0)
        };
        (
            along(x, self.size.0, fit.across(), width),
            along(y, self.size.1, fit.down(), height),
        )
    }
}

impl PointerHandler for Screen {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let (x, y) = self.place(event.position);
            match event.kind {
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => {
                    if self.is_on {
                        self.is_pressed = true;
                        self.say(Input::Touch(Touch::Down, x, y));
                    } else {
                        self.wake();
                    }
                }
                PointerEventKind::Motion { .. } if self.is_pressed => {
                    self.say(Input::Touch(Touch::Moves, x, y));
                }
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => {
                    if std::mem::take(&mut self.is_pressed) {
                        self.say(Input::Touch(Touch::Up, x, y));
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    let turn = (-vertical.absolute).to_f32().unwrap_or(0.0);
                    if turn != 0.0 {
                        self.say(Input::Wheel(turn));
                    }
                }
                _ => {}
            }
        }
    }
}
