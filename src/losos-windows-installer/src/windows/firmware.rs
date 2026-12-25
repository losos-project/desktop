//! The firmware's variables, and the boot entries they hold.
use miette::{IntoDiagnostic, Result, WrapErr, bail};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ENVVAR_NOT_FOUND, GetLastError, HANDLE, LUID,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SYSTEM_ENVIRONMENT_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::WindowsProgramming::{
    GetFirmwareEnvironmentVariableW, SetFirmwareEnvironmentVariableExW,
};

use super::{last_error, wide};
use crate::efi;

pub(super) fn enable_firmware_access() -> Result<()> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: token is valid for the call.
    if unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &raw mut token,
        )
    } == 0
    {
        return Err(last_error()).into_diagnostic();
    }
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
    // SAFETY: token is open and privileges valid for the call.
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
    // SAFETY: no arguments.
    let error = unsafe { GetLastError() };
    // SAFETY: token was opened above.
    unsafe { CloseHandle(token) };
    if !adjusted || error != 0 {
        bail!("Windows did not allow access to the firmware's boot entries");
    }
    Ok(())
}

pub(super) fn get_variable(name: &str) -> Result<Option<Vec<u8>>> {
    let (name_w, guid) = (wide(name), wide(efi::GLOBAL_VARIABLE));
    let mut buf = vec![0u8; 4096];
    let len = u32::try_from(buf.len()).into_diagnostic()?;
    // SAFETY: buf is valid for its length.
    let n = unsafe {
        GetFirmwareEnvironmentVariableW(
            name_w.as_ptr(),
            guid.as_ptr(),
            buf.as_mut_ptr().cast(),
            len,
        )
    };
    if n == 0 {
        // SAFETY: no arguments.
        if unsafe { GetLastError() } == ERROR_ENVVAR_NOT_FOUND {
            return Ok(None);
        }
        return Err(last_error())
            .into_diagnostic()
            .wrap_err_with(|| format!("reading the firmware variable {name}"));
    }
    buf.truncate(n as usize);
    Ok(Some(buf))
}

/// Sets `name`, or deletes it when `data` is empty.
pub(super) fn set_variable(name: &str, data: &[u8]) -> Result<()> {
    let (name_w, guid) = (wide(name), wide(efi::GLOBAL_VARIABLE));
    let len = u32::try_from(data.len()).into_diagnostic()?;
    // SAFETY: data is valid for its length.
    let ok = unsafe {
        SetFirmwareEnvironmentVariableExW(
            name_w.as_ptr(),
            guid.as_ptr(),
            data.as_ptr().cast(),
            len,
            efi::ATTRIBUTES,
        )
    };
    if ok == 0 {
        return Err(last_error())
            .into_diagnostic()
            .wrap_err_with(|| format!("writing the firmware variable {name}"));
    }
    Ok(())
}

/// A `Boot####` number and its load option.
pub(super) type BootEntry = (u16, Vec<u8>);

/// Every `Boot####` the firmware's order names, with its contents.
pub(super) fn boot_entries() -> Result<(Vec<u16>, Vec<BootEntry>)> {
    let order = efi::parse_order(&get_variable("BootOrder")?.unwrap_or_default());
    let mut entries = Vec::new();
    for &n in &order {
        if let Some(data) = get_variable(&efi::boot_variable(n))? {
            entries.push((n, data));
        }
    }
    Ok((order, entries))
}

pub(super) fn is_ours(option: &[u8], loader: &str) -> bool {
    efi::file_path(option).is_some_and(|p| p.eq_ignore_ascii_case(loader))
}
