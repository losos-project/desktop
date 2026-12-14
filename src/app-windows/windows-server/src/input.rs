//! Input into the guest, through `SendInput`, and what the host asks of a
//! window: raise, resize, close.
//!
//! The pointer goes by position on the guest's screen: where the window
//! is now, plus where in it. Keys go by their place on the keyboard, as
//! scan codes, so a shortcut works on any layout; a key that types a
//! character goes as that character instead (`KEYEVENTF_UNICODE`), so what
//! the person's layout printed is what comes out whatever layout the guest
//! has.

use std::collections::HashMap;
use std::mem::size_of;

use app_server_core::Tracked;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsZoomed,
    PostMessageW, SetCursorPos, SetForegroundWindow, SetWindowPos, ShowWindow, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOZORDER, SW_RESTORE, WM_CLOSE,
};

use crate::keymap::{self, Scan};
use crate::windows::{frame_of, handle_of, rect_of};

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}

fn keyboard(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn scan_input(scan: Scan, down: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if scan.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    keyboard(0, scan.code, flags)
}

fn unicode_input(unit: u16, down: bool) -> INPUT {
    let mut flags = KEYEVENTF_UNICODE;
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    keyboard(0, unit, flags)
}

/// Where a point of a window is on the guest's screen, in pixels.
fn screen(window: &Tracked, x: f64, y: f64) -> (i32, i32) {
    let frame = frame_of(handle_of(window.info.window));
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

/// How a key that is down went in, so its release matches.
enum Held {
    Scan(Scan),
    Unicode(Vec<u16>),
}

#[derive(Default)]
pub struct Keyboard {
    held: HashMap<u32, Held>,
}

impl Keyboard {
    pub fn key(&mut self, code: u32, pressed: bool, modifiers: u32, text: Option<&str>) {
        if !pressed {
            match self.held.remove(&code) {
                Some(Held::Scan(scan)) => send(&[scan_input(scan, false)]),
                Some(Held::Unicode(units)) => {
                    let ups: Vec<INPUT> = units.iter().map(|u| unicode_input(*u, false)).collect();
                    send(&ups);
                }
                None => {
                    if let Some(scan) = keymap::scan(code) {
                        send(&[scan_input(scan, false)]);
                    }
                }
            }
            return;
        }
        let typed = text
            .filter(|t| {
                let mut chars = t.chars();
                matches!((chars.next(), chars.next()), (Some(c), None)
                    if !c.is_control() && !c.is_whitespace())
            })
            .filter(|_| !keymap::is_modifier(code) && !keymap::is_shortcut(modifiers));
        if let Some(text) = typed {
            let units: Vec<u16> = text.encode_utf16().collect();
            // A repeat of a key already down goes down again, as a held key
            // repeats on a keyboard.
            let downs: Vec<INPUT> = units.iter().map(|u| unicode_input(*u, true)).collect();
            send(&downs);
            self.held.insert(code, Held::Unicode(units));
        } else if let Some(scan) = keymap::scan(code) {
            send(&[scan_input(scan, true)]);
            self.held.insert(code, Held::Scan(scan));
        }
    }

    /// Lets go of everything held: keys a host that went away was holding
    /// would stay down on the guest.
    pub fn release_all(&mut self) {
        let codes: Vec<u32> = self.held.keys().copied().collect();
        for code in codes {
            self.key(code, false, 0, None);
        }
    }
}

/// Types text as it is, for what the host's layout or input method
/// composed.
pub fn text(text: &str) {
    let mut inputs = Vec::new();
    for c in text.chars() {
        if c == '\n' || c == '\r' {
            let enter = Scan {
                code: 0x1C,
                extended: false,
            };
            inputs.push(scan_input(enter, true));
            inputs.push(scan_input(enter, false));
            continue;
        }
        let mut units = [0u16; 2];
        for unit in c.encode_utf16(&mut units) {
            inputs.push(unicode_input(*unit, true));
            inputs.push(unicode_input(*unit, false));
        }
    }
    if !inputs.is_empty() {
        send(&inputs);
    }
}

/// Brings a window to the front and gives it the keyboard, which Windows
/// lets only the program that has the foreground do; sharing its input
/// queue for a moment makes this one such.
pub fn raise(window: u32) {
    let window = handle_of(window);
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
    let handle = handle_of(window.info.window);
    let outer = rect_of(handle);
    let frame = frame_of(handle);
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
        let _ = PostMessageW(Some(handle_of(window)), WM_CLOSE, WPARAM(0), LPARAM(0));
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
