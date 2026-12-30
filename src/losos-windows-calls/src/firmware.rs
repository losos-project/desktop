//! The firmware's variables.

use std::io;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ENVVAR_NOT_FOUND, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SYSTEM_ENVIRONMENT_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::WindowsProgramming::{
    GetFirmwareEnvironmentVariableW, SetFirmwareEnvironmentVariableExW,
};

use crate::call::Call;

/// The variables the firmware keeps, its boot entries among them.
pub struct Firmware;

impl Firmware {
    /// Turns on the privilege this process needs to read and write them.
    /// `false` when its account does not hold it.
    ///
    /// # Errors
    /// When Windows does not give this process's token.
    pub fn enable_access() -> io::Result<bool> {
        let mut token: HANDLE = std::ptr::null_mut();
        let access = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
        // SAFETY: `token` is valid for the call, and the process's handle
        // is a constant that is always valid.
        if unsafe { OpenProcessToken(GetCurrentProcess(), access, &raw mut token) } == 0 {
            return Err(Call::error());
        }
        let enabled = Self::enable_privilege(token);
        // SAFETY: `token` was opened above, and nothing uses it after this.
        unsafe { CloseHandle(token) };
        Ok(enabled)
    }

    /// Turns it on in `token`, which is open.
    fn enable_privilege(token: HANDLE) -> bool {
        let mut luid = LUID {
            LowPart: 0,
            HighPart: 0,
        };
        // SAFETY: the name is a static wide string; luid is valid.
        let found = unsafe {
            LookupPrivilegeValueW(std::ptr::null(), SE_SYSTEM_ENVIRONMENT_NAME, &raw mut luid)
        };
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: `privileges` holds the one entry it counts, and no
        // answer is asked for. A token that is not open is an error.
        let adjusted = found != 0
            && unsafe {
                AdjustTokenPrivileges(
                    token,
                    0,
                    &raw const privileges,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            } != 0;
        // AdjustTokenPrivileges succeeds without granting a privilege the
        // account does not hold, and says so only in the last error.
        adjusted && Call::error().raw_os_error() == Some(0)
    }

    /// The variable `name` of `vendor`, a GUID in braces; `None` when there
    /// is none. One over 4096 bytes is an error.
    ///
    /// # Errors
    /// When the firmware does not give it.
    pub fn variable(name: &str, vendor: &str) -> io::Result<Option<Vec<u8>>> {
        let (name, vendor) = (Call::wide(name), Call::wide(vendor));
        let mut buf = vec![0u8; 4096];
        let len = u32::try_from(buf.len()).map_err(io::Error::other)?;
        // SAFETY: both strings end in 0, and buf is valid for its length.
        let n = unsafe {
            GetFirmwareEnvironmentVariableW(
                name.as_ptr(),
                vendor.as_ptr(),
                buf.as_mut_ptr().cast(),
                len,
            )
        };
        if n == 0 {
            let error = Call::error();
            return if error.raw_os_error() == Some(ERROR_ENVVAR_NOT_FOUND.cast_signed()) {
                Ok(None)
            } else {
                Err(error)
            };
        }
        buf.truncate(n as usize);
        Ok(Some(buf))
    }

    /// Sets the variable `name` of `vendor` with the UEFI attribute bits
    /// `attributes`, or deletes it when `data` is empty.
    ///
    /// # Errors
    /// When the firmware does not take it.
    pub fn set_variable(name: &str, vendor: &str, attributes: u32, data: &[u8]) -> io::Result<()> {
        let (name, vendor) = (Call::wide(name), Call::wide(vendor));
        let len = u32::try_from(data.len()).map_err(io::Error::other)?;
        // SAFETY: both strings end in 0, and data is valid for its length.
        let ok = unsafe {
            SetFirmwareEnvironmentVariableExW(
                name.as_ptr(),
                vendor.as_ptr(),
                data.as_ptr().cast(),
                len,
                attributes,
            )
        };
        if ok == 0 { Err(Call::error()) } else { Ok(()) }
    }
}
