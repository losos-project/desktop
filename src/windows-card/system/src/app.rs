use std::io;
use std::ptr;

use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::handle::Handle;

/// An entry of the Start menu, by the name that Windows gives it there.
#[derive(Clone, Copy, Debug)]
pub struct App<'a>(&'a str);

impl<'a> App<'a> {
    #[must_use]
    pub const fn new(name: &'a str) -> Self {
        Self(name)
    }

    /// Starts it as the Start menu does, but out of this process, so that it
    /// inherits where this one looks for libraries.
    ///
    /// # Errors
    /// If there is no such app, or Windows cannot start it.
    pub fn start(self) -> io::Result<()> {
        let file = Handle::name(&format!(r"shell:AppsFolder\{}", self.0));
        let mut what = SHELLEXECUTEINFOW {
            cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(io::Error::other)?,
            // This process ends right after, and asks nobody anything.
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpFile: file.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..SHELLEXECUTEINFOW::default()
        };
        let threads = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: the name outlives the call, which reads the rest of the
        // structure. The shell's own extensions need COM.
        unsafe {
            CoInitializeEx(ptr::null(), threads.cast_unsigned());
            Handle::check(ShellExecuteExW(&raw mut what))
        }
    }
}
