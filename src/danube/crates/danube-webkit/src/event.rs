//! The pointer's and the keyboard's events, as a view takes them.

use crate::ffi::{
    wpe_event_keyboard_new, wpe_event_pointer_button_new, wpe_event_pointer_move_new,
    wpe_event_ref, wpe_event_scroll_new, wpe_event_unref, WPEEvent, WPEEventType, WPEInputSource,
    WPEModifiers, WPE_INPUT_SOURCE_KEYBOARD,
};

use super::object::{counted, never_null, NonNull, PhantomData};
use super::{gbool, View, FALSE};

counted!(
    /// An input event for a view.
    Event(WPEEvent, wpe_event_ref, wpe_event_unref)
);

/// The pointer when something happens to it: over which view and where,
/// which device moves it, and the buttons and keys held.
pub struct Pointer<'a> {
    pub view: &'a View,
    pub source: WPEInputSource,
    /// In milliseconds, on a clock of the caller's.
    pub time: u32,
    pub modifiers: WPEModifiers,
    pub x: f64,
    pub y: f64,
}

impl Event {
    fn new(ptr: *mut WPEEvent) -> Self {
        never_null(unsafe { Self::owned(ptr) })
    }

    /// The pointer moved by `dx`, `dy` to where it is, or left the view.
    #[must_use]
    pub fn pointer_move(kind: WPEEventType, at: &Pointer, dx: f64, dy: f64) -> Self {
        Self::new(unsafe {
            wpe_event_pointer_move_new(
                kind,
                at.view.as_ptr(),
                at.source,
                at.time,
                at.modifiers,
                at.x,
                at.y,
                dx,
                dy,
            )
        })
    }

    /// `button` went down or up; `press_count` is [`View::press_count`]'s.
    #[must_use]
    pub fn pointer_button(kind: WPEEventType, at: &Pointer, button: u32, press_count: u32) -> Self {
        Self::new(unsafe {
            wpe_event_pointer_button_new(
                kind,
                at.view.as_ptr(),
                at.source,
                at.time,
                at.modifiers,
                button,
                at.x,
                at.y,
                press_count,
            )
        })
    }

    /// The wheel or the fingers scrolled by `dx`, `dy`: in pixels when
    /// `precise`, else in steps.
    #[must_use]
    pub fn scroll(at: &Pointer, dx: f64, dy: f64, precise: bool) -> Self {
        Self::new(unsafe {
            wpe_event_scroll_new(
                at.view.as_ptr(),
                at.source,
                at.time,
                at.modifiers,
                dx,
                dy,
                gbool(precise),
                FALSE,
                at.x,
                at.y,
            )
        })
    }

    #[must_use]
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
