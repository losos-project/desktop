use std::io;
use std::os::windows::io::OwnedHandle;

use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_DUP_HANDLE};

use crate::handle::Handle;

/// Another program, which can be given handles.
#[derive(Debug)]
pub struct Program(OwnedHandle);

impl Program {
    pub(crate) fn numbered(number: u32) -> io::Result<Self> {
        // SAFETY: only numbers go in, and the handle is made for us.
        unsafe { Handle::own(OpenProcess(PROCESS_DUP_HANDLE, 0, number)) }.map(Self)
    }

    pub(crate) const fn handle(&self) -> &OwnedHandle {
        &self.0
    }
}
