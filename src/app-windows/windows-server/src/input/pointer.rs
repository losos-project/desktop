//! The pointer: where it is, its buttons and its wheel.

use app_server_core::Tracked;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

use crate::tracker::Geometry;

use super::events::{mouse, send};

/// Where a point of a window is on the guest's screen, in pixels.
fn screen(window: &Tracked, x: f64, y: f64) -> (i32, i32) {
    let frame = Geometry::frame_of(Geometry::handle_of(window.info.window));
    (
        frame.left + (x * window.info.scale).round() as i32,
        frame.top + (y * window.info.scale).round() as i32,
    )
}

#[derive(Default)]
pub struct PointerState {
    buttons: u8,
}

impl PointerState {
    pub fn moved(&mut self, window: &Tracked, x: f64, y: f64) {
        let (px, py) = screen(window, x, y);
        unsafe {
            let _ = SetCursorPos(px, py);
        }
    }

    pub fn button(&mut self, window: &Tracked, button: u8, pressed: bool, x: f64, y: f64) {
        self.moved(window, x, y);
        let flag = match (button, pressed) {
            (0, true) => MOUSEEVENTF_LEFTDOWN,
            (0, false) => MOUSEEVENTF_LEFTUP,
            (1, true) => MOUSEEVENTF_RIGHTDOWN,
            (1, false) => MOUSEEVENTF_RIGHTUP,
            (2, true) => MOUSEEVENTF_MIDDLEDOWN,
            (2, false) => MOUSEEVENTF_MIDDLEUP,
            _ => return,
        };
        if button < 8 {
            if pressed {
                self.buttons |= 1 << button;
            } else {
                self.buttons &= !(1 << button);
            }
        }
        send(&[mouse(flag, 0)]);
    }

    pub fn scroll(&mut self, window: &Tracked, x: f64, y: f64, dx: f64, dy: f64) {
        self.moved(window, x, y);
        // One notch of a wheel is 120; Wayland counts about 15 to a notch.
        // Down is negative for Windows, as is left.
        let notches = |v: f64| (v * 8.0).round() as i32;
        let mut inputs = Vec::new();
        if dy != 0.0 {
            inputs.push(mouse(MOUSEEVENTF_WHEEL, -notches(dy)));
        }
        if dx != 0.0 {
            inputs.push(mouse(MOUSEEVENTF_HWHEEL, notches(dx)));
        }
        if !inputs.is_empty() {
            send(&inputs);
        }
    }
}
