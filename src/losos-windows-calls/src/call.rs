//! What every call takes and gives in the same way.

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;

/// A call of the Windows API.
pub(crate) struct Call;

impl Call {
    /// `text` as the calls take it: UTF-16 with a 0 at its end. A 0 inside
    /// ends it there.
    pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain(Some(0)).collect()
    }

    /// The size of a `T`, as the calls take it.
    pub(crate) fn size_of<T>() -> u32 {
        u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
    }

    /// The error the last call of this thread left.
    pub(crate) fn error() -> io::Error {
        io::Error::last_os_error()
    }
}
