//! Memory a disk opened without the cache can be read into.
use std::ops::{Deref, DerefMut};

/// A zeroed buffer aligned for a disk opened without the cache: the storage
/// stack may refuse a buffer at an address the device cannot DMA from.
pub struct AlignedBuf {
    /// Longer than asked for by one alignment, so that an aligned part of
    /// the asked length is in it wherever it was allocated.
    bytes: Vec<u8>,
    start: usize,
    len: usize,
}

const ALIGN: usize = 4096;

impl AlignedBuf {
    /// A zeroed buffer of `len` bytes.
    ///
    /// # Panics
    /// When `len` is 0, or more than a program can address.
    #[must_use]
    pub fn new(len: usize) -> AlignedBuf {
        assert!(len > 0);
        let bytes = vec![0; len.checked_add(ALIGN).expect("a valid length")];
        // The vector is never resized, so its bytes stay at this address.
        let start = bytes.as_ptr().addr().wrapping_neg() % ALIGN;
        AlignedBuf { bytes, start, len }
    }
}

impl Deref for AlignedBuf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes[self.start..][..self.len]
    }
}

impl DerefMut for AlignedBuf {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[self.start..][..self.len]
    }
}

#[cfg(test)]
mod tests;
