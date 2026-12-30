//! Numbers in the registry.

use std::io;

use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
};

use crate::call::Call;

/// `HKEY_LOCAL_MACHINE`.
pub struct LocalMachine;

impl LocalMachine {
    /// The number `value` of `key` holds; `None` when there is none, or it
    /// is no number.
    #[must_use]
    pub fn dword(key: &str, value: &str) -> Option<u32> {
        let (key, value) = (Call::wide(key), Call::wide(value));
        let mut data = 0u32;
        let mut size = Call::size_of::<u32>();
        // SAFETY: both names end in 0, and `size` says how much `data`
        // holds, which only a value of that type is written to.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut data).cast(),
                &raw mut size,
            )
        };
        (status == 0).then_some(data)
    }

    /// Sets `value` of `key` to `data`, and makes the key when it is not
    /// there.
    ///
    /// # Errors
    /// When this user may not.
    pub fn set_dword(key: &str, value: &str, data: u32) -> io::Result<()> {
        let (key, value) = (Call::wide(key), Call::wide(value));
        // SAFETY: both names end in 0, and data lives across the call and
        // the size matches.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                REG_DWORD,
                (&raw const data).cast(),
                Call::size_of::<u32>(),
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status.cast_signed()))
        }
    }
}
