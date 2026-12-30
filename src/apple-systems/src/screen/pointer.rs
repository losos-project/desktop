//! The mouse: a finger that is on the screen while its left button is down,
//! or a Mac's own mouse.

use num_traits::ToPrimitive as _;
use smithay_client_toolkit::{
    reexports::client::{Connection, QueueHandle, protocol::wl_pointer::WlPointer},
    seat::pointer::{BTN_LEFT, PointerEvent, PointerEventKind, PointerHandler},
};

use super::{Screen, draw::Fit};
use crate::{
    panel::{Input, Touch},
    system::System,
};

/// What the mouse is to the system.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pointing {
    /// A finger, and whether it touches the screen.
    Finger(bool),
    /// A mouse, with a bit for each button that is down.
    Mouse(u32),
}

impl Pointing {
    pub const fn on(system: System) -> Self {
        if system.is_mac() {
            Self::Mouse(0)
        } else {
            Self::Finger(false)
        }
    }

    /// The bit of the button with Linux's `code`: the left one, the right,
    /// the middle, back and forward.
    fn bit(code: u32) -> Option<u32> {
        code.checked_sub(BTN_LEFT)
            .filter(|button| *button < 5)
            .map(|button| 1 << button)
    }

    /// What a button does, with the pointer at `x` and `y`.
    fn button(&mut self, code: u32, is_down: bool, (x, y): (f32, f32)) -> Option<Input> {
        let bit = Self::bit(code)?;
        match self {
            Self::Finger(touches) => {
                if code != BTN_LEFT || *touches == is_down {
                    return None;
                }
                *touches = is_down;
                let touch = if is_down { Touch::Down } else { Touch::Up };
                Some(Input::Touch(touch, x, y))
            }
            Self::Mouse(down) => {
                *down = if is_down { *down | bit } else { *down & !bit };
                Some(Input::Mouse(*down, x, y))
            }
        }
    }

    /// What a move to `x` and `y` does.
    const fn moves(self, (x, y): (f32, f32)) -> Option<Input> {
        match self {
            Self::Finger(false) => None,
            Self::Finger(true) => Some(Input::Touch(Touch::Moves, x, y)),
            Self::Mouse(down) => Some(Input::Mouse(down, x, y)),
        }
    }

    /// What the wheel does that Wayland says went `down` and `right`. A step
    /// is 15 there, and three lines on a Mac.
    fn wheel(self, down: f64, right: f64) -> Option<Input> {
        let turn = |far: f64| far.to_f32().unwrap_or(0.0);
        let (down, right) = match self {
            Self::Finger(_) => (turn(-down), 0.0),
            Self::Mouse(_) => (turn(down / 5.0), turn(right / 5.0)),
        };
        (down != 0.0 || right != 0.0).then_some(Input::Wheel(down, right))
    }
}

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
            let place = self.place(event.position);
            let input = match event.kind {
                PointerEventKind::Press { .. } if !self.is_on => {
                    self.wake();
                    None
                }
                PointerEventKind::Press { button, .. } => self.pointing.button(button, true, place),
                PointerEventKind::Release { button, .. } => {
                    self.pointing.button(button, false, place)
                }
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.pointing.moves(place)
                }
                PointerEventKind::Axis {
                    vertical,
                    horizontal,
                    ..
                } => self.pointing.wheel(vertical.absolute, horizontal.absolute),
                PointerEventKind::Leave { .. } => None,
            };
            if let Some(input) = input {
                self.say(input);
            }
        }
    }
}

#[cfg(test)]
mod tests;
