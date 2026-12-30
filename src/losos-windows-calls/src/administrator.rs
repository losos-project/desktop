//! Administrator rights.

use std::io;
use std::path::Path;

use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::call::Call;

/// The administrator's rights that UAC gives a process.
pub struct Administrator;

impl Administrator {
    /// Whether this process has them.
    #[must_use]
    pub fn is_current() -> bool {
        // SAFETY: no arguments, no preconditions.
        unsafe { IsUserAnAdmin() != 0 }
    }

    /// Starts `program` with them, once the person agreed in UAC's
    /// question. `arguments` is its command line, quoted already.
    ///
    /// # Errors
    /// When they are not given, or it does not start.
    pub fn start(program: &Path, arguments: &str) -> io::Result<()> {
        let (verb, file, parameters) = (
            Call::wide("runas"),
            Call::wide(program),
            Call::wide(arguments),
        );
        let mut info = SHELLEXECUTEINFOW {
            cbSize: Call::size_of::<SHELLEXECUTEINFOW>(),
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            lpParameters: parameters.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..SHELLEXECUTEINFOW::default()
        };
        // SAFETY: info says its own size, and every string in it ends in 0
        // and outlives the call, as does info.
        if unsafe { ShellExecuteExW(&raw mut info) } == 0 {
            return Err(Call::error());
        }
        Ok(())
    }
}
