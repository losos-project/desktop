//! Windows and menus through Accessibility: raising and resizing a window,
//! closing it, and reading an app's menu bar for the host's global menu.
//!
//! Accessibility knows windows as elements of their app, not by the window
//! server's numbers; `_AXUIElementGetWindow` gives an element's number. It
//! is private, and every window manager for macOS (Rectangle, yabai,
//! `AltTab`) relies on it, for want of any public way to do the same.

mod menu;

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};

use crate::apps;
pub use menu::{activate_menu, menus};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn _AXUIElementGetWindow(element: &AXUIElement, window: *mut u32) -> AXError;
}

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = ptr::null();
    let error = unsafe {
        element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value))
    };
    if error != AXError::Success || value.is_null() {
        return None;
    }
    Some(unsafe { CFRetained::from_raw(NonNull::new_unchecked(value.cast_mut())) })
}

fn children(element: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    let Some(value) = attribute(element, name) else {
        return Vec::new();
    };
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    let array: &CFArray<AXUIElement> = unsafe { array.cast_unchecked() };
    array.iter().collect()
}

fn string(element: &AXUIElement, name: &str) -> Option<String> {
    attribute(element, name)?
        .downcast_ref::<CFString>()
        .map(ToString::to_string)
}

fn window(pid: i32, id: u32) -> Option<CFRetained<AXUIElement>> {
    let app = unsafe { AXUIElement::new_application(pid) };
    children(&app, "AXWindows").into_iter().find(|w| {
        let mut number = 0u32;
        let found = unsafe { _AXUIElementGetWindow(w, &raw mut number) };
        found == AXError::Success && number == id
    })
}

/// Brings a window to the front of macOS's screen and its app forward, so
/// keys go to it and clicks land on it.
pub fn raise(pid: i32, id: u32) {
    apps::activate(pid);
    if let Some(w) = window(pid, id) {
        unsafe {
            w.set_attribute_value(&CFString::from_str("AXMain"), CFBoolean::new(true));
            w.perform_action(&CFString::from_str("AXRaise"));
        }
    }
}

/// Asks a window to be this size, in points; the app may keep it within
/// its own limits.
pub fn resize(pid: i32, id: u32, width: f64, height: f64) {
    let Some(w) = window(pid, id) else { return };
    // macOS keeps a window on its screen by shrinking a size that would
    // run past the screen's edge from where the window is, so it goes to
    // the top left first. It is pushed below the menu bar by macOS itself.
    let mut origin = CGPoint { x: 0.0, y: 0.0 };
    if let Some(value) = unsafe {
        AXValue::new(
            AXValueType::CGPoint,
            NonNull::from(&mut origin).cast::<c_void>(),
        )
    } {
        unsafe { w.set_attribute_value(&CFString::from_str("AXPosition"), &value) };
    }
    let mut size = CGSize { width, height };
    let Some(value) = (unsafe {
        AXValue::new(
            AXValueType::CGSize,
            NonNull::from(&mut size).cast::<c_void>(),
        )
    }) else {
        return;
    };
    // Some apps take a new size in steps, clamping it against the size they
    // had, so it is asked twice.
    for _ in 0..2 {
        unsafe { w.set_attribute_value(&CFString::from_str("AXSize"), &value) };
    }
}

/// Closes a window the way its close button does, so an app with unsaved
/// work asks about it first.
pub fn close(pid: i32, id: u32) {
    let Some(w) = window(pid, id) else { return };
    if let Some(button) = attribute(&w, "AXCloseButton") {
        if let Some(button) = button.downcast_ref::<AXUIElement>() {
            unsafe { button.perform_action(&CFString::from_str("AXPress")) };
        }
    }
}
