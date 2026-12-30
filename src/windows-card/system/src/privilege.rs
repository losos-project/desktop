use std::io;
use std::os::windows::io::OwnedHandle;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GetLastError, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_LOCK_MEMORY_NAME,
    SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::handle::Handle;

/// Something this process may do once it says that it wants to.
#[derive(Clone, Copy, Debug)]
pub enum Privilege {
    /// Memory in large pages, which Windows neither moves nor writes to the
    /// disk. SYSTEM has it.
    LockMemory,
}

impl Privilege {
    /// # Errors
    /// If the account of this process does not have it.
    pub fn take(self) -> io::Result<()> {
        let Self::LockMemory = self;
        let mut token = ptr::null_mut();
        // SAFETY: this process's own token, opened for us.
        let token: OwnedHandle = unsafe {
            Handle::check(OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES,
                &raw mut token,
            ))?;
            Handle::own(token)
        }?;
        let mut luid = LUID::default();
        // SAFETY: the name is Windows' own, and the number is ours.
        Handle::check(unsafe {
            LookupPrivilegeValueW(ptr::null(), SE_LOCK_MEMORY_NAME, &raw mut luid)
        })?;
        let wanted = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: the list has the one entry that it counts. The call
        // succeeds without giving anything, too, and the last error says so.
        unsafe {
            Handle::check(AdjustTokenPrivileges(
                Handle::raw(&token),
                0,
                &raw const wanted,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
            ))?;
            if GetLastError() == ERROR_SUCCESS {
                return Ok(());
            }
        }
        Err(io::Error::last_os_error())
    }
}
