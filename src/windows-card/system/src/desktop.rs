use std::io;
use std::os::windows::io::OwnedHandle;
use std::ptr;

use windows_sys::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID,
    TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessWithTokenW, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

use crate::handle::Handle;

/// The desktop of the person who is signed in, as explorer.exe has it.
#[derive(Debug)]
pub struct Desktop(OwnedHandle);

impl Desktop {
    /// # Errors
    /// If explorer.exe does not run, or this process may not ask it.
    pub fn find() -> io::Result<Self> {
        let mut number = 0;
        // SAFETY: without a window there is no process, and the next call
        // fails.
        unsafe { GetWindowThreadProcessId(GetShellWindow(), &raw mut number) };
        // SAFETY: only numbers go in, and the handle is made for us.
        let explorer =
            unsafe { Handle::own(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, number)) }?;
        let mut token = ptr::null_mut();
        // SAFETY: the process is open, and the token is opened for us.
        let token = unsafe {
            let raw = Handle::raw(&explorer);
            Handle::check(OpenProcessToken(raw, TOKEN_DUPLICATE, &raw mut token))?;
            Handle::own(token)
        }?;
        let access = TOKEN_QUERY
            | TOKEN_ASSIGN_PRIMARY
            | TOKEN_DUPLICATE
            | TOKEN_ADJUST_DEFAULT
            | TOKEN_ADJUST_SESSIONID;
        let mut copy = ptr::null_mut();
        // SAFETY: the token is open, and its copy is made for us.
        let copy = unsafe {
            Handle::check(DuplicateTokenEx(
                Handle::raw(&token),
                access,
                ptr::null(),
                SecurityImpersonation,
                TokenPrimary,
                &raw mut copy,
            ))?;
            Handle::own(copy)
        }?;
        Ok(Self(copy))
    }

    /// Runs a command line with the rights that explorer.exe has, which are
    /// not an administrator's.
    ///
    /// # Errors
    /// If Windows cannot.
    pub fn run(&self, command: &str) -> io::Result<()> {
        let mut command = Handle::name(command);
        let start = STARTUPINFOW {
            cb: u32::try_from(size_of::<STARTUPINFOW>()).map_err(io::Error::other)?,
            ..STARTUPINFOW::default()
        };
        let mut process = PROCESS_INFORMATION::default();
        // SAFETY: the command line is ours to be written to, and what is not
        // given is Windows' to choose. Both handles are made for us.
        unsafe {
            Handle::check(CreateProcessWithTokenW(
                Handle::raw(&self.0),
                0,
                ptr::null(),
                command.as_mut_ptr(),
                0,
                ptr::null(),
                ptr::null(),
                &raw const start,
                &raw mut process,
            ))?;
            Handle::own(process.hThread)?;
            Handle::own(process.hProcess)?;
        }
        Ok(())
    }
}
