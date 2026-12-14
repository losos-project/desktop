//! The guest's clipboard.

use std::time::Duration;

use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

use super::wide;

/// The clipboard's change count, and its text if it has some.
pub fn clipboard() -> (u64, Option<String>) {
    const CF_UNICODETEXT: u32 = 13;
    let count = u64::from(unsafe { GetClipboardSequenceNumber() });
    unsafe {
        // Another program may have it open for a moment.
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if !opened {
            return (count, None);
        }
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|handle| {
            let at = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0));
            if at.is_null() {
                return None;
            }
            let mut len = 0;
            let text = at as *const u16;
            while *text.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));
            Some(text)
        });
        let _ = CloseClipboard();
        (count, text)
    }
}

pub fn set_clipboard(text: &str) {
    const CF_UNICODETEXT: u32 = 13;
    let units = wide(text);
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let at = GlobalLock(memory);
            if !at.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), at as *mut u16, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(
                    CF_UNICODETEXT,
                    Some(windows::Win32::Foundation::HANDLE(memory.0)),
                );
            }
        }
        let _ = CloseClipboard();
    }
}
