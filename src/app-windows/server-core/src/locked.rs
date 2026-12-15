//! Locks that a panicking thread does not poison for everyone else.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A lock that is taken even if a thread panicked while it held it: what
/// it guards stays usable, which suits a server that should outlive one
/// connection's trouble.
pub trait Locked<T> {
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
