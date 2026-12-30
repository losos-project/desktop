use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Threading::CreateEventW;

/// Turns what Windows' calls return into Rust's results.
pub struct Handle;

impl Handle {
    /// The error of this thread's last call, if it failed.
    pub fn check(done: i32) -> io::Result<()> {
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Takes a handle that a call made for us.
    ///
    /// # Safety
    /// The handle is new and nobody else closes it.
    pub unsafe fn own(handle: HANDLE) -> io::Result<OwnedHandle> {
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: as above.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    /// Something that a read or a write says it is done with.
    pub fn event() -> io::Result<OwnedHandle> {
        // SAFETY: an event without a name, made for us.
        unsafe { Self::own(CreateEventW(ptr::null(), 1, 0, ptr::null())) }
    }

    pub fn raw(handle: &OwnedHandle) -> HANDLE {
        handle.as_raw_handle()
    }

    /// A name as Windows takes it.
    pub fn name(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }
}
