//! GLib's main loop and its sources.

use std::ptr;

use crate::ffi::*;

use super::object::*;
use super::{gbool, FALSE, G_PRIORITY_DEFAULT};

counted!(
    /// The thread's main loop; WebKit runs inside it.
    MainLoop(GMainLoop, g_main_loop_ref, g_main_loop_unref)
);

impl Default for MainLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl MainLoop {
    pub fn new() -> Self {
        unsafe { Self::owned(g_main_loop_new(ptr::null_mut(), FALSE)) }
            .expect("GLib allocates or aborts")
    }

    pub fn run(&self) {
        unsafe { g_main_loop_run(self.as_ptr()) }
    }

    pub fn quit(&self) {
        unsafe { g_main_loop_quit(self.as_ptr()) }
    }
}

unsafe extern "C" fn source<F: FnMut() -> bool>(data: gpointer) -> gboolean {
    gbool(unsafe { (*(data as *mut F))() })
}

unsafe extern "C" fn free_source<F>(data: gpointer) {
    drop(unsafe { Box::from_raw(data as *mut F) });
}

/// Runs `f` on the main loop's thread as soon as it is idle, and again
/// while it returns `true`. Safe from any thread: this is how GLib takes
/// work from others.
pub fn idle_add<F: FnMut() -> bool + Send + 'static>(f: F) {
    let data = Box::into_raw(Box::new(f)) as gpointer;
    unsafe {
        g_idle_add_full(
            G_PRIORITY_DEFAULT,
            Some(source::<F>),
            data,
            Some(free_source::<F>),
        )
    };
}

/// Runs `f` every `millis` while it returns `true`; the source's id, for
/// [`source_remove`].
pub fn timeout_add<F: FnMut() -> bool + 'static>(millis: u32, f: F) -> u32 {
    let data = Box::into_raw(Box::new(f)) as gpointer;
    unsafe {
        g_timeout_add_full(
            G_PRIORITY_DEFAULT,
            millis,
            Some(source::<F>),
            data,
            Some(free_source::<F>),
        )
    }
}

/// Stops a source [`timeout_add`] made, before it returned `false`.
pub fn source_remove(id: u32) {
    unsafe { g_source_remove(id) };
}
