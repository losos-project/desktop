//! What `pam_prompt` allocates for a typed answer.

use std::{
    ffi::{c_char, c_void, CStr},
    ptr::NonNull,
};

/// One typed answer, which can be a password: it is overwritten before its
/// memory goes back to malloc, where the next owner could read it.
pub(crate) struct Typed(NonNull<c_char>);

impl Typed {
    /// Takes `answer` over, unless there is none.
    ///
    /// # Safety
    /// `answer` is null, or a NUL-terminated string from malloc that nobody
    /// else uses or frees.
    pub(crate) unsafe fn take(answer: *mut c_char) -> Option<Self> {
        NonNull::new(answer).map(Self)
    }

    /// A copy of the text.
    pub(crate) fn text(&self) -> String {
        // SAFETY: a NUL-terminated string, alive until `self` is dropped.
        unsafe { CStr::from_ptr(self.0.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    /// Writes zeros over the text, also where the compiler sees no reader.
    fn overwrite(&mut self) {
        // SAFETY: as in `text`.
        let length = unsafe { CStr::from_ptr(self.0.as_ptr()) }.count_bytes();
        // SAFETY: `length` bytes come before the NUL, and `self` owns them.
        unsafe { libc::explicit_bzero(self.0.as_ptr().cast::<c_void>(), length) };
    }
}

impl Drop for Typed {
    fn drop(&mut self) {
        self.overwrite();
        // SAFETY: malloc's memory, freed once, by its owner.
        unsafe { libc::free(self.0.as_ptr().cast::<c_void>()) };
    }
}

#[cfg(test)]
mod tests;
