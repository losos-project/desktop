//! The pointer: where it is, its buttons and its wheel.

use app_server_core::Tracked;
use enigo::{Axis, Button, Coordinate, Direction, Mouse};

use super::Input;
use crate::pixels::Pixels;

impl Input {
    /// Where a point of a window is on the guest's screen, in pixels.
    fn screen(window: &Tracked, x: f64, y: f64) -> (i32, i32) {
        let at = |origin: f64, offset: f64| (origin + offset * window.info.scale).pixels();
        (at(window.info.x, x), at(window.info.y, y))
    }

    pub fn moved(&mut self, window: &Tracked, x: f64, y: f64) {
        let (px, py) = Self::screen(window, x, y);
        if let Some(enigo) = self.enigo.as_mut() {
            let _ = enigo.move_mouse(px, py, Coordinate::Abs);
        }
    }

    pub fn button(&mut self, window: &Tracked, button: u8, pressed: bool, x: f64, y: f64) {
        self.moved(window, x, y);
        let which = match button {
            0 => Button::Left,
            1 => Button::Right,
            2 => Button::Middle,
            _ => return,
        };
        let direction = if pressed {
            Direction::Press
        } else {
            Direction::Release
        };
        if let Some(enigo) = self.enigo.as_mut() {
            let _ = enigo.button(which, direction);
        }
    }

    /// Scrolls by the host's pixels, a notch to every fifteen.
    pub fn scroll(&mut self, window: &Tracked, x: f64, y: f64, dx: f64, dy: f64) {
        self.moved(window, x, y);
        let notches = |v: f64| {
            if v == 0.0 {
                0
            } else {
                (v / 15.0).round().abs().max(1.0).copysign(v).pixels()
            }
        };
        if let Some(enigo) = self.enigo.as_mut() {
            let _ = enigo.scroll(notches(dy), Axis::Vertical);
            let _ = enigo.scroll(notches(dx), Axis::Horizontal);
        }
    }
}
