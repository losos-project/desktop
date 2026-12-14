//! What the host asks of a window: raise, resize, close.

use app_server_core::Tracked;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsZoomed,
    PostMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER, SW_RESTORE, WM_CLOSE,
};

use crate::keymap::Scan;
use crate::tracker::Geometry;

use super::events::{scan_input, send};

/// Brings a window to the front and gives it the keyboard, which Windows
/// lets only the program that has the foreground do; sharing its input
/// queue for a moment makes this one such.
pub fn raise(window: u32) {
    let window = Geometry::handle_of(window);
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let front: HWND = GetForegroundWindow();
        if front == window {
            return;
        }
        let theirs = GetWindowThreadProcessId(front, None);
        let ours = GetCurrentThreadId();
        let shared = theirs != 0 && theirs != ours;
        if shared {
            let _ = AttachThreadInput(ours, theirs, true);
        }
        let _ = BringWindowToTop(window);
        let _ = SetForegroundWindow(window);
        if shared {
            let _ = AttachThreadInput(ours, theirs, false);
        }
    }
}

/// Resizes a window so that what shows of it, less its invisible borders,
/// is `width` by `height` logical units.
pub fn resize(window: &Tracked, width: f64, height: f64) {
    let handle = Geometry::handle_of(window.info.window);
    let outer = Geometry::rect_of(handle);
    let frame = Geometry::frame_of(handle);
    let borders = (
        (outer.right - outer.left) - (frame.right - frame.left),
        (outer.bottom - outer.top) - (frame.bottom - frame.top),
    );
    let target = (
        (width * window.info.scale).round() as i32 + borders.0,
        (height * window.info.scale).round() as i32 + borders.1,
    );
    if target == (outer.right - outer.left, outer.bottom - outer.top) {
        return;
    }
    unsafe {
        // A maximized window ignores its size until it is let go of.
        if IsZoomed(handle).as_bool() {
            let _ = ShowWindow(handle, SW_RESTORE);
        }
        let _ = SetWindowPos(
            handle,
            None,
            0,
            0,
            target.0,
            target.1,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Asks a window to close, as its close button does.
pub fn close(window: u32) {
    unsafe {
        let _ = PostMessageW(
            Some(Geometry::handle_of(window)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

/// Presses and releases Escape, which closes a menu.
pub fn escape() {
    let esc = Scan {
        code: 0x01,
        extended: false,
    };
    send(&[scan_input(esc, true), scan_input(esc, false)]);
}
