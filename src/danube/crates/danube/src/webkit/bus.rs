//! The session bus: calling a method on it, and hearing signals.

use std::ffi::c_char;
use std::ptr;

use crate::ffi::*;

use super::finish::{boxed, Finish};
use super::object::*;
use super::{cstring, string, take_error};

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
        let (dest, path, interface, method) = (cstring(dest), cstring(path), cstring(interface), cstring(method));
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

    /// Calls `f` with the name and arguments of every signal `sender`
    /// emits on `interface` at `path`, for as long as the connection lives.
    pub fn on_signal<F: Fn(&str, Vec<Arg>) + 'static>(&self, sender: &str, interface: &str, path: &str, f: F) {
        self.subscribe(sender, interface, Some(path), move |_, signal, args| f(signal, args));
    }

    /// As [`Self::on_signal`], at any path, which `f` is told: a portal
    /// answers each request on an object of its own.
    pub fn on_signal_anywhere<F: Fn(&str, &str, Vec<Arg>) + 'static>(&self, sender: &str, interface: &str, f: F) {
        self.subscribe(sender, interface, None, f);
    }

    fn subscribe<F: Fn(&str, &str, Vec<Arg>) + 'static>(&self, sender: &str, interface: &str, path: Option<&str>, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&str, &str, Vec<Arg>)>(
            _: *mut GDBusConnection,
            _sender: *const c_char,
            path: *const c_char,
            _interface: *const c_char,
            signal: *const c_char,
            parameters: *mut GVariant,
            data: gpointer,
        ) {
            let path = unsafe { string(path) }.unwrap_or_default();
            let signal = unsafe { string(signal) }.unwrap_or_default();
            unsafe { (*(data as *const F))(&path, &signal, args(parameters)) }
        }
        unsafe extern "C" fn free<F>(data: gpointer) {
            drop(unsafe { Box::from_raw(data as *mut F) });
        }
        let (sender, interface) = (cstring(sender), cstring(interface));
        let path = path.map(cstring);
        let data = Box::into_raw(Box::new(f)) as gpointer;
        unsafe {
            g_dbus_connection_signal_subscribe(
                self.as_ptr(),
                sender.as_ptr(),
                interface.as_ptr(),
                ptr::null(),
                path.as_ref().map_or(ptr::null(), |p| p.as_ptr()),
                ptr::null(),
                G_DBUS_SIGNAL_FLAGS_NONE,
                Some(trampoline::<F>),
                data,
                Some(free::<F>),
            );
        }
    }

    /// This connection's own name on the bus (`:1.42`), which the portals
    /// put in the path of each request they answer.
    pub fn unique_name(&self) -> String {
        unsafe { string(g_dbus_connection_get_unique_name(self.as_ptr())) }.unwrap_or_default()
    }

    /// Calls `method` and waits for its reply, for a caller with no main
    /// loop running.
    pub fn call_sync(&self, dest: &str, path: &str, interface: &str, method: &str, arguments: &Var) -> Replied {
        let (dest, path, interface, method) = (cstring(dest), cstring(path), cstring(interface), cstring(method));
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
