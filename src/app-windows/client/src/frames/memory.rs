//! How much of this machine's memory a guest's pictures may take.
//!
//! The guest chooses how many windows it has, how big they are and how
//! often they are drawn, so no limit on any one of those holds the whole.
//! What is kept for pictures is counted here instead, all windows together:
//! video waiting to be decoded, what a decoder keeps to decode the next
//! picture against, and the pictures and buffers that are shown.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Memory for pictures, shared by everything that keeps one.
#[derive(Clone)]
pub struct Memory(Arc<Taken>);

struct Taken {
    bytes: AtomicUsize,
    limit: usize,
}

impl Default for Memory {
    /// 3 GiB: a window that is being drawn takes about six pictures and its
    /// decoder's own, 33 MB each at 4K and 133 MB at 8K, so about ten 4K
    /// windows or three 8K ones can be, and more can stand still.
    fn default() -> Self {
        Memory::of(3 << 30)
    }
}

impl Memory {
    pub fn of(limit: usize) -> Self {
        Memory(Arc::new(Taken {
            bytes: AtomicUsize::new(0),
            limit,
        }))
    }

    /// Room for `bytes` more, until the share is dropped, or nothing when
    /// they do not fit.
    pub fn reserve(&self, bytes: usize) -> Option<Share> {
        let more = |taken: usize| taken.checked_add(bytes).filter(|all| *all <= self.0.limit);
        self.0
            .bytes
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, more)
            .ok()?;
        Some(Share {
            memory: self.clone(),
            bytes,
        })
    }

    #[cfg(test)]
    pub fn taken(&self) -> usize {
        self.0.bytes.load(Ordering::Relaxed)
    }
}

/// A part of [`Memory`], given back when it is dropped: it lives in the same
/// place as the bytes it stands for.
pub struct Share {
    memory: Memory,
    bytes: usize,
}

impl Drop for Share {
    fn drop(&mut self) {
        self.memory.0.bytes.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_fit_is_refused_until_something_goes() {
        let memory = Memory::of(100);
        let first = memory.reserve(60).unwrap();
        assert!(memory.reserve(41).is_none());
        assert!(memory.reserve(usize::MAX).is_none());
        let second = memory.reserve(40).unwrap();
        drop(first);
        assert_eq!(memory.taken(), 40);
        drop(second);
        assert_eq!(memory.taken(), 0);
    }

    #[test]
    fn several_large_windows_fit() {
        for (windows, pixels) in [(12, 3840 * 2160), (3, 7680 * 4320)] {
            let memory = Memory::default();
            let kept: Option<Vec<_>> = (0..windows * 6)
                .map(|_| memory.reserve(pixels * 4))
                .collect();
            assert!(kept.is_some());
        }
    }
}
