//! Owning an object of C's by one reference, and connecting closures to a
//! `GObject`'s signals. The `use` lines are what the macros' expansions name.

use std::ffi::CString;
pub(super) use std::marker::PhantomData;
pub(super) use std::mem::ManuallyDrop;
pub(super) use std::ptr::NonNull;

use crate::ffi::{g_signal_connect_data, gpointer, GCallback, GClosure};

/// A `GObject`, held by one reference.
macro_rules! object {
    ($(#[$doc:meta])* $name:ident($raw:ty)) => {
        $(#[$doc])*
        pub struct $name {
            ptr: NonNull<$raw>,
            /// Pins the object to its thread: a raw pointer is neither
            /// `Send` nor `Sync`.
            _thread: PhantomData<*mut ()>,
        }

        #[allow(dead_code)]
        impl $name {
            /// Takes over a reference WebKit handed out (transfer full).
            pub(in crate) unsafe fn owned(ptr: *mut $raw) -> Option<Self> {
                NonNull::new(ptr).map(|ptr| Self {
                    ptr,
                    _thread: PhantomData,
                })
            }

            /// Adds a reference to an object WebKit keeps (transfer none).
            pub(in crate) unsafe fn borrowed(ptr: *mut $raw) -> Option<Self> {
                let object = unsafe { Self::owned(ptr) }?;
                unsafe { g_object_ref(ptr.cast()) };
                Some(object)
            }

            /// An object a signal is passing, for the handler's duration:
            /// no reference taken, none given back.
            pub(in crate) unsafe fn passing(ptr: *mut $raw) -> ManuallyDrop<Self> {
                ManuallyDrop::new(unsafe { Self::owned(ptr) }.expect("a signal never passes NULL"))
            }

            pub(in crate) fn as_ptr(&self) -> *mut $raw {
                self.ptr.as_ptr()
            }

            /// Connects `f` to `signal` through `trampoline`, a C function
            /// of the signal's signature that calls `f` from its data.
            pub(in crate) fn connect<F: 'static>(&self, signal: &str, trampoline: *const (), f: F) {
                unsafe { connect(self.as_ptr().cast(), signal, trampoline, f) }
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                unsafe { Self::borrowed(self.as_ptr()) }.expect("a held object is not NULL")
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                unsafe { g_object_unref(self.as_ptr().cast()) }
            }
        }
    };
}

/// A reference-counted type of WPE's or WebKit's that is not a `GObject`.
macro_rules! counted {
    ($(#[$doc:meta])* $name:ident($raw:ty, $ref:ident, $unref:ident)) => {
        $(#[$doc])*
        pub struct $name {
            ptr: NonNull<$raw>,
            _thread: PhantomData<*mut ()>,
        }

        impl $name {
            pub(in crate) unsafe fn owned(ptr: *mut $raw) -> Option<Self> {
                NonNull::new(ptr).map(|ptr| Self {
                    ptr,
                    _thread: PhantomData,
                })
            }

            pub(in crate) fn as_ptr(&self) -> *mut $raw {
                self.ptr.as_ptr()
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                unsafe { Self::owned($ref(self.as_ptr())) }.expect("ref returns its argument")
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                unsafe { $unref(self.as_ptr()) }
            }
        }
    };
}

pub(super) use {counted, object};

/// The object behind a call that never returns NULL: a constructor, which
/// aborts the process when memory runs out, or a getter for a part its
/// owner always has.
#[track_caller]
pub(super) fn never_null<T>(object: Option<T>) -> T {
    object.expect("WebKit, WPE and GLib never return NULL here")
}

/// Connects `f` to `signal` on `instance`. `f` is boxed as the handler's
/// data and freed by `GObject` when the signal is disconnected, which is
/// when the object dies.
///
/// # Safety
/// `trampoline` must be an `unsafe extern "C"` function of the signal's
/// signature that reads its data as `*const F`, and `instance` a live
/// `GObject`.
pub(super) unsafe fn connect<F: 'static>(
    instance: gpointer,
    signal: &str,
    trampoline: *const (),
    f: F,
) {
    unsafe extern "C" fn free<F>(data: gpointer, _: *mut GClosure) {
        drop(unsafe { Box::from_raw(data.cast::<F>()) });
    }
    let signal = CString::new(signal).expect("signal names have no NUL");
    let data = Box::into_raw(Box::new(f)) as gpointer;
    // SAFETY: a plain function pointer as the GCallback GObject stores;
    // GObject calls it back with the signal's own signature.
    let handler: GCallback =
        Some(unsafe { std::mem::transmute::<*const (), unsafe extern "C" fn()>(trampoline) });
    unsafe { g_signal_connect_data(instance, signal.as_ptr(), handler, data, Some(free::<F>), 0) };
}
