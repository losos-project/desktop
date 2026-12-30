//! This process's console on Windows: whether it has one, and attaching to
//! the process that started it so a Windows-subsystem program can still
//! print from a terminal. `Quiet` runs console programs without a window.

mod quiet;

pub use quiet::Quiet;

/// The window of the console this process is attached to, if any.
#[must_use]
pub fn window() -> Option<u32> {
    #[cfg(windows)]
    {
        sys::window()
    }
    #[cfg(not(windows))]
    None
}

/// Use the parent's console so `selftest` and `apps` still print when this
/// program is a Windows-subsystem binary. Does nothing when there is none
/// (a scheduled task, Explorer).
pub fn attach_parent() {
    #[cfg(windows)]
    sys::attach_parent();
}

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetConsoleWindow, ATTACH_PARENT_PROCESS,
    };

    pub fn window() -> Option<u32> {
        // SAFETY: GetConsoleWindow reads this process's console slot. It
        // returns null when there is none.
        let hwnd = unsafe { GetConsoleWindow() };
        // HWND values fit in 32 bits, which is how the window list names them.
        #[allow(clippy::cast_possible_truncation)]
        let id = hwnd as usize as u32;
        (id != 0).then_some(id)
    }

    pub fn attach_parent() {
        // SAFETY: ATTACH_PARENT_PROCESS is the documented way to take the
        // console of the process that started this one. It fails when there
        // is none, and does not replace stdio the parent already redirected.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_console_off_windows() {
        attach_parent();
        #[cfg(not(windows))]
        assert_eq!(window(), None);
    }
}
