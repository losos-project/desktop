//! How many requests are served at once. A peer that makes them without end
//! gets no more threads than there are slots, and hears no for the rest.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// The places there are, shared by whoever hands them out.
#[derive(Clone, Debug)]
pub struct Slots {
    free: Arc<AtomicUsize>,
}

/// One request's place, free again when dropped.
#[derive(Debug)]
pub struct Slot {
    free: Arc<AtomicUsize>,
}

impl Slots {
    pub fn new(count: usize) -> Self {
        Slots {
            free: Arc::new(AtomicUsize::new(count)),
        }
    }

    /// A place, when one is free.
    pub fn take(&self) -> Option<Slot> {
        self.free
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |free| {
                free.checked_sub(1)
            })
            .ok()
            .map(|_| Slot {
                free: Arc::clone(&self.free),
            })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.free.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_given_back() {
        let slots = Slots::new(1);
        let first = slots.take();
        assert!(first.is_some());
        assert!(slots.take().is_none());
        drop(first);
        assert!(slots.take().is_some());
    }
}
