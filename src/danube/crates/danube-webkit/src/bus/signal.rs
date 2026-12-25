//! Hearing the signals others emit on the bus.

use std::ffi::c_char;
use std::ptr;

use super::value::{args, Arg};
use super::Bus;
use crate::ffi::{
    g_dbus_connection_signal_subscribe, gpointer, GDBusConnection, GVariant,
    G_DBUS_SIGNAL_FLAGS_NONE,
};
use crate::{cstring, string};

impl Bus {
    /// Calls `f` with the name and arguments of every signal `sender`
    /// emits on `interface` at `path`, for as long as the connection lives.
    pub fn on_signal<F: Fn(&str, Vec<Arg>) + 'static>(
        &self,
        sender: &str,
        interface: &str,
        path: &str,
        f: F,
    ) {
        self.subscribe(sender, interface, Some(path), move |_, signal, args| {
            f(signal, args);
        });
    }

    /// As [`Self::on_signal`], at any path, which `f` is told: a portal
    /// answers each request on an object of its own.
    pub fn on_signal_anywhere<F: Fn(&str, &str, Vec<Arg>) + 'static>(
        &self,
        sender: &str,
        interface: &str,
        f: F,
    ) {
        self.subscribe(sender, interface, None, f);
    }

    fn subscribe<F: Fn(&str, &str, Vec<Arg>) + 'static>(
        &self,
        sender: &str,
        interface: &str,
        path: Option<&str>,
        f: F,
    ) {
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
            drop(unsafe { Box::from_raw(data.cast::<F>()) });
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
}
