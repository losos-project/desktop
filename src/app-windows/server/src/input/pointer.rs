//! The pointer: moves, drags, clicks and scrolling.

use std::time::{Duration, Instant};

use app_server_core::Tracked;
use num_traits::ToPrimitive;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventField, CGEventType, CGMouseButton, CGScrollEventUnit};

use super::{post, source};

/// The pointer as one connection drives it: which buttons it holds, so a
/// move while one is down is a drag, and its recent clicks, so two quick
/// ones are a double click as macOS counts them.
#[derive(Default)]
pub struct PointerState {
    held: [bool; 3],
    last_click: Option<(u8, Instant, f64, f64, i64)>,
}

/// The double-click interval macOS uses unless someone changed it.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

fn global(window: &Tracked, x: f64, y: f64) -> CGPoint {
    CGPoint {
        x: window.info.x + x,
        y: window.info.y + y,
    }
}

fn mouse_button(button: u8) -> CGMouseButton {
    match button {
        1 => CGMouseButton::Right,
        2 => CGMouseButton::Center,
        _ => CGMouseButton::Left,
    }
}

/// A scroll distance to the nearest pixel.
fn whole(distance: f64) -> i32 {
    distance
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX))
        .to_i32()
        .unwrap_or(0)
}

impl PointerState {
    pub fn moved(&mut self, window: &Tracked, x: f64, y: f64) {
        let (kind, button) = if self.held[0] {
            (CGEventType::LeftMouseDragged, CGMouseButton::Left)
        } else if self.held[1] {
            (CGEventType::RightMouseDragged, CGMouseButton::Right)
        } else if self.held[2] {
            (CGEventType::OtherMouseDragged, CGMouseButton::Center)
        } else {
            (CGEventType::MouseMoved, CGMouseButton::Left)
        };
        post(CGEvent::new_mouse_event(
            source().as_deref(),
            kind,
            global(window, x, y),
            button,
        ));
    }

    pub fn button(&mut self, window: &Tracked, button: u8, pressed: bool, x: f64, y: f64) {
        let button = button.min(2);
        self.held[button as usize] = pressed;
        let kind = match (button, pressed) {
            (0, true) => CGEventType::LeftMouseDown,
            (0, false) => CGEventType::LeftMouseUp,
            (1, true) => CGEventType::RightMouseDown,
            (1, false) => CGEventType::RightMouseUp,
            (_, true) => CGEventType::OtherMouseDown,
            (_, false) => CGEventType::OtherMouseUp,
        };
        let point = global(window, x, y);
        // A press close in time and place to the last one of the same
        // button counts on from it; its release carries the same count.
        let clicks = match (pressed, self.last_click) {
            (true, Some((b, at, px, py, n)))
                if b == button
                    && at.elapsed() < DOUBLE_CLICK
                    && (px - point.x).abs() < 4.0
                    && (py - point.y).abs() < 4.0 =>
            {
                n + 1
            }
            (false, Some((b, _, _, _, n))) if b == button => n,
            _ => 1,
        };
        if pressed {
            self.last_click = Some((button, Instant::now(), point.x, point.y, clicks));
        }
        let event =
            CGEvent::new_mouse_event(source().as_deref(), kind, point, mouse_button(button));
        CGEvent::set_integer_value_field(
            event.as_deref(),
            CGEventField::MouseEventClickState,
            clicks,
        );
        post(event);
    }

    pub fn scroll(&mut self, window: &Tracked, x: f64, y: f64, dx: f64, dy: f64) {
        // Scrolling goes to what is under the pointer, so it goes there
        // first.
        self.moved(window, x, y);
        // Wayland counts down as positive, macOS up.
        let event = CGEvent::new_scroll_wheel_event2(
            source().as_deref(),
            CGScrollEventUnit::Pixel,
            2,
            whole(-dy),
            whole(-dx),
            0,
        );
        post(event);
    }
}
