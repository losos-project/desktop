//! The pointer's and the keyboard's events, as a view takes them.

use crate::ffi::*;

use super::object::*;
use super::{gbool, View, FALSE};

counted!(
    /// An input event for a view.
    Event(WPEEvent, wpe_event_ref, wpe_event_unref)
);

impl Event {
    fn new(ptr: *mut WPEEvent) -> Self {
        unsafe { Self::owned(ptr) }.expect("WPE allocates or aborts")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pointer_move(
        kind: WPEEventType,
        view: &View,
        source: WPEInputSource,
        time: u32,
        modifiers: WPEModifiers,
        x: f64,
        y: f64,
        dx: f64,
        dy: f64,
    ) -> Self {
        Self::new(unsafe {
            wpe_event_pointer_move_new(kind, view.as_ptr(), source, time, modifiers, x, y, dx, dy)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pointer_button(
        kind: WPEEventType,
        view: &View,
        source: WPEInputSource,
        time: u32,
        modifiers: WPEModifiers,
        button: u32,
        x: f64,
        y: f64,
        press_count: u32,
    ) -> Self {
        Self::new(unsafe {
            wpe_event_pointer_button_new(
                kind,
                view.as_ptr(),
                source,
                time,
                modifiers,
                button,
                x,
                y,
                press_count,
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn scroll(
        view: &View,
        source: WPEInputSource,
        time: u32,
        modifiers: WPEModifiers,
        dx: f64,
        dy: f64,
        precise: bool,
        x: f64,
        y: f64,
    ) -> Self {
        Self::new(unsafe {
            wpe_event_scroll_new(
                view.as_ptr(),
                source,
                time,
                modifiers,
                dx,
                dy,
                gbool(precise),
                FALSE,
                x,
                y,
            )
        })
    }

    pub fn keyboard(
        kind: WPEEventType,
        view: &View,
        time: u32,
        modifiers: WPEModifiers,
        keycode: u32,
        keyval: u32,
    ) -> Self {
        Self::new(unsafe {
            wpe_event_keyboard_new(
                kind,
                view.as_ptr(),
                WPE_INPUT_SOURCE_KEYBOARD,
                time,
                modifiers,
                keycode,
                keyval,
            )
        })
    }
}
