//! How a call of GIO's ends: the closure an async one calls back, the result
//! its `_finish` function reads, and the error either kind sets.

use crate::ffi::{g_error_free, gpointer, GAsyncReadyCallback, GAsyncResult, GError, GObject};

use super::string;

/// Runs a boxed `FnOnce` as a GIO async callback; `finish` turns the
/// result into what the closure takes.
unsafe extern "C" fn ready<T, F: FnOnce(T)>(
    source: *mut GObject,
    result: *mut GAsyncResult,
    data: gpointer,
) where
    T: Finish,
{
    let f = unsafe { Box::from_raw(data.cast::<F>()) };
    f(unsafe { T::finish(source, result) });
}

/// `f` boxed as an async call's callback and data.
pub(super) fn boxed<T: Finish, F: FnOnce(T) + 'static>(f: F) -> (GAsyncReadyCallback, gpointer) {
    (Some(ready::<T, F>), Box::into_raw(Box::new(f)) as gpointer)
}

/// What an async call hands back, read from its `_finish` function.
pub(super) trait Finish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self;
}

/// Takes a `GError`'s message and frees it.
pub(super) unsafe fn take_error(error: *mut GError) -> String {
    if error.is_null() {
        return "unknown error".into();
    }
    let message = unsafe { string((*error).message) }.unwrap_or_default();
    unsafe { g_error_free(error) };
    message
}
