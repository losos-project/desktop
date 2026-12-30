//! An open disk or volume, and its driver's control calls.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::IO::DeviceIoControl;

use crate::buffer::Buffer;
use crate::call::Call;

/// A device this crate opened itself, because a control call on a handle
/// opened for overlapped calls could write its answer after it returned.
#[derive(Debug)]
pub(crate) struct Device(File);

impl Device {
    /// Opens `\\.\` and `name`, which others may read and write meanwhile.
    pub(crate) fn open(name: &str, options: &mut OpenOptions) -> io::Result<Self> {
        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(format!(r"\\.\{name}"))
            .map(Self)
    }

    pub(crate) fn file(&self) -> &File {
        &self.0
    }

    /// The call `code`, answered into `output`.
    pub(crate) fn ask(&self, code: u32, output: &mut Buffer) -> io::Result<()> {
        self.control(code, None, Some(output))
    }

    /// The call `code`, with the first `len` bytes of `input` when there is
    /// one, and no answer.
    pub(crate) fn tell(&self, code: u32, input: Option<(&Buffer, usize)>) -> io::Result<()> {
        self.control(code, input, None)
    }

    fn control(
        &self,
        code: u32,
        input: Option<(&Buffer, usize)>,
        output: Option<&mut Buffer>,
    ) -> io::Result<()> {
        let (from, from_len) = input.map_or((std::ptr::null(), 0), |(buffer, len)| {
            (buffer.as_ptr(), len.min(buffer.len()))
        });
        let (to, to_len) = output.map_or((std::ptr::null_mut(), 0), |buffer| {
            (buffer.as_mut_ptr(), buffer.len())
        });
        let from_len = u32::try_from(from_len).map_err(io::Error::other)?;
        let to_len = u32::try_from(to_len).map_err(io::Error::other)?;
        let mut returned = 0u32;
        // SAFETY: each buffer is null with length 0 or valid for its
        // length, and as the handle was not opened for overlapped calls,
        // nothing is written once the call has returned.
        let ok = unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                code,
                from,
                from_len,
                to,
                to_len,
                &raw mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { Err(Call::error()) } else { Ok(()) }
    }
}
