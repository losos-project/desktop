//! Memory that changes hands between the host and this module.

use std::ptr::slice_from_raw_parts_mut;

/// A buffer that crosses is a boxed slice, whose allocation is exactly its
/// length, so a pointer and a length are all either side needs to free it.
pub(crate) struct Buffer(Box<[u8]>);

impl Buffer {
    /// `len` zeros, for the host to write over.
    pub(crate) fn zeroed(len: usize) -> Self {
        Self(vec![0; len].into_boxed_slice())
    }

    /// Hands the buffer to the host, which gives it back to be freed.
    pub(crate) fn into_host(self) -> (*mut u8, usize) {
        let len = self.0.len();
        (Box::into_raw(self.0).cast::<u8>(), len)
    }

    /// Takes a buffer back from the host.
    ///
    /// # Safety
    /// `ptr` and `len` are what [`Buffer::into_host`] gave, and the host does
    /// not use them again.
    pub(crate) unsafe fn from_host(ptr: *mut u8, len: usize) -> Self {
        // SAFETY: the box `into_host` took apart, put together once.
        Self(unsafe { Box::from_raw(slice_from_raw_parts_mut(ptr, len)) })
    }

    /// What `decide` says about this text. Invalid UTF-8 is answered with
    /// the empty string, which every caller already treats as "no".
    pub(crate) fn answer(self, decide: fn(&str) -> String) -> Self {
        let output = std::str::from_utf8(&self.0).map(decide).unwrap_or_default();
        Self(output.into_bytes().into_boxed_slice())
    }
}

#[cfg(test)]
mod tests;
