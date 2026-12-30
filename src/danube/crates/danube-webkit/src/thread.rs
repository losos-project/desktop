//! The one thread that WebKit, its objects and GLib's main loop belong to.

use std::ptr;

use crate::ffi::{g_main_context_acquire, g_main_context_is_owner};
use crate::FALSE;

/// WebKit takes the thread that first calls it as its own, and so does this.
/// An object cannot leave its thread, as its type is not `Send`; what makes
/// one, or a source with a closure that cannot leave its thread, checks here.
pub(super) struct WebKitThread;

impl WebKitThread {
    /// # Panics
    /// On any thread but the one that called this first, which owns GLib's
    /// default main context from then on.
    #[track_caller]
    pub(super) fn check() {
        // SAFETY: null is the default context, and both calls may be made
        // on any thread.
        let owned = unsafe {
            g_main_context_is_owner(ptr::null_mut()) != FALSE
                || g_main_context_acquire(ptr::null_mut()) != FALSE
        };
        assert!(
            owned,
            "WebKit and GLib's main loop are used on one thread only"
        );
    }
}
