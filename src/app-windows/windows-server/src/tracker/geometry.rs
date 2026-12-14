//! Where a window is, and the number Windows and the host call it by.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// Windows and their places, by the host's number for them.
pub struct Geometry;

impl Geometry {
    /// The host's number for a window.
    pub fn id_of(window: HWND) -> u32 {
        window.0 as usize as u32
    }

    pub fn handle_of(id: u32) -> HWND {
        HWND(id as usize as *mut _)
    }

    /// What a person sees of a window: its rectangle less the invisible
    /// borders Windows 10 and 11 give it to be resized by.
    pub fn frame_of(window: HWND) -> RECT {
        unsafe {
            let mut frame = RECT::default();
            if DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                std::ptr::from_mut(&mut frame).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
            {
                return frame;
            }
            let _ = GetWindowRect(window, &mut frame);
            frame
        }
    }

    /// The whole rectangle, invisible borders and all.
    pub fn rect_of(window: HWND) -> RECT {
        let mut rect = RECT::default();
        unsafe {
            let _ = GetWindowRect(window, &mut rect);
        }
        rect
    }
}
