//! The session bus: calling a method on it, and hearing signals.

use std::ptr;

use crate::ffi::*;

use super::finish::{boxed, Finish};
use super::object::*;
use super::{cstring, string, take_error};

mod signal;
mod value;

use value::args;
pub use value::{Arg, Var};

object!(
    /// A connection to the session bus.
    Bus(GDBusConnection)
);

/// A call's reply arguments, or its error's message.
pub type Replied = Result<Vec<Arg>, String>;

struct CallFinish(Replied);

impl Finish for CallFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        let mut error = ptr::null_mut();
        let reply = unsafe { g_dbus_connection_call_finish(source.cast(), result, &mut error) };
        if reply.is_null() {
            return Self(Err(unsafe { take_error(error) }));
        }
        let parsed = unsafe { args(reply) };
        unsafe { g_variant_unref(reply) };
        Self(Ok(parsed))
    }
}

impl Bus {
    /// The session bus, or why there is none (the sandbox may have been
    /// given no bus at all).
    pub fn session() -> Result<Self, String> {
        let mut error = ptr::null_mut();
        let bus = unsafe { g_bus_get_sync(G_BUS_TYPE_SESSION, ptr::null_mut(), &mut error) };
        unsafe { Self::owned(bus) }.ok_or_else(|| unsafe { take_error(error) })
    }

    /// Calls `method` on `dest` with `args` (a [`Var::Tuple`]), and hands
    /// `done` the reply.
    pub fn call<F: FnOnce(Replied) + 'static>(
        &self,
        dest: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: &Var,
        done: F,
    ) {
        // The bus's default timeout.
        self.call_waiting(dest, path, interface, method, args, -1, done);
    }

    /// As [`Self::call`], waiting up to `timeout_ms` for the reply: for a
    /// service D-Bus starts on this call, which on a slow machine takes
    /// longer than the bus's default 25 seconds.
    #[allow(clippy::too_many_arguments)]
    pub fn call_waiting<F: FnOnce(Replied) + 'static>(
        &self,
        dest: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: &Var,
        timeout_ms: i32,
        done: F,
    ) {
        let (dest, path, interface, method) = (
            cstring(dest),
            cstring(path),
            cstring(interface),
            cstring(method),
        );
        let (callback, data) = boxed(move |CallFinish(reply)| done(reply));
        unsafe {
            g_dbus_connection_call(
                self.as_ptr(),
                dest.as_ptr(),
                path.as_ptr(),
                interface.as_ptr(),
                method.as_ptr(),
                args.to_gvariant(),
                ptr::null(),
                G_DBUS_CALL_FLAGS_NONE,
                timeout_ms,
                ptr::null_mut(),
                callback,
                data,
            )
        }
    }

    /// This connection's own name on the bus (`:1.42`), which the portals
    /// put in the path of each request they answer.
    pub fn unique_name(&self) -> String {
        unsafe { string(g_dbus_connection_get_unique_name(self.as_ptr())) }.unwrap_or_default()
    }

    /// Calls `method` and waits for its reply, for a caller with no main
    /// loop running.
    pub fn call_sync(
        &self,
        dest: &str,
        path: &str,
        interface: &str,
        method: &str,
        arguments: &Var,
    ) -> Replied {
        let (dest, path, interface, method) = (
            cstring(dest),
            cstring(path),
            cstring(interface),
            cstring(method),
        );
        let mut error = ptr::null_mut();
        let reply = unsafe {
            g_dbus_connection_call_sync(
                self.as_ptr(),
                dest.as_ptr(),
                path.as_ptr(),
                interface.as_ptr(),
                method.as_ptr(),
                arguments.to_gvariant(),
                ptr::null(),
                G_DBUS_CALL_FLAGS_NONE,
                -1,
                ptr::null_mut(),
                &mut error,
            )
        };
        if reply.is_null() {
            return Err(unsafe { take_error(error) });
        }
        let parsed = unsafe { args(reply) };
        unsafe { g_variant_unref(reply) };
        Ok(parsed)
    }
}
