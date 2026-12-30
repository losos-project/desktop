//! Rust that a framework calls.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process;

/// A call from a framework into this crate.
pub(crate) struct Callback;

impl Callback {
    /// Runs what a framework called for. The frameworks are not written for a
    /// panic that unwinds through them, so the program ends here, after the
    /// panic's own message.
    pub(crate) fn run(called: impl FnOnce()) {
        if catch_unwind(AssertUnwindSafe(called)).is_err() {
            process::abort();
        }
    }
}
