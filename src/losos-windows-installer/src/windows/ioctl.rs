//! The disk driver's control calls, and the aligned buffers they fill.
use std::io;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::IO::DeviceIoControl;

use super::last_error;

pub(super) fn ioctl(handle: HANDLE, code: u32, input: &[u8], output: &mut [u8]) -> io::Result<u32> {
    let input_len = u32::try_from(input.len()).map_err(io::Error::other)?;
    let output_len = u32::try_from(output.len()).map_err(io::Error::other)?;
    let mut returned = 0u32;
    // SAFETY: the buffers are valid for their lengths for the call.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            code,
            if input.is_empty() {
                std::ptr::null()
            } else {
                input.as_ptr().cast()
            },
            input_len,
            if output.is_empty() {
                std::ptr::null_mut()
            } else {
                output.as_mut_ptr().cast()
            },
            output_len,
            &raw mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(returned)
    }
}

/// A buffer aligned for the structs the layout calls fill.
pub(super) fn buffer(bytes: usize) -> Vec<u64> {
    vec![0u64; bytes.div_ceil(8)]
}

pub(super) fn bytes_of(buf: &mut [u64]) -> &mut [u8] {
    // SAFETY: u64 has no invalid bit patterns and u8 no alignment.
    unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast(), buf.len() * 8) }
}
