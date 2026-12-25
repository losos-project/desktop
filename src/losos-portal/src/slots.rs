//! How many requests are served at once. A peer that makes them without end
//! gets no more threads than there are slots, and hears no for the rest.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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
    #[must_use]
    pub fn new(count: usize) -> Self {
        Slots {
            free: Arc::new(AtomicUsize::new(count)),
        }
    }

    /// A place, when one is free.
    #[must_use]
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

/// The places each peer has for itself, so that one of them cannot take
/// everybody's.
#[derive(Debug)]
pub struct Shares {
    each: usize,
    /// By the peer's vsock address.
    taken: Mutex<HashMap<u32, Slots>>,
}

impl Shares {
    #[must_use]
    pub fn new(each: usize) -> Self {
        Shares {
            each,
            taken: Mutex::default(),
        }
    }

    /// A place of `peer`'s, when it has one free.
    ///
    /// # Panics
    /// If another thread panicked while it took one.
    pub fn take(&self, peer: u32) -> Option<Slot> {
        self.taken
            .lock()
            .unwrap()
            .entry(peer)
            .or_insert_with(|| Slots::new(self.each))
            .take()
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

    #[test]
    fn one_peer_leaves_the_others_their_places() {
        let shares = Shares::new(16);
        let mut held: Vec<_> = (0..16).map(|_| shares.take(4200)).collect();
        assert!(held.iter().all(Option::is_some));
        assert!(shares.take(4200).is_none());
        assert!(shares.take(4201).is_some());
        held.pop();
        assert!(shares.take(4200).is_some());
    }
}
