//! Content blocker rule sets, compiled by WebKit and kept in its store.

use std::path::Path;
use std::ptr;

use crate::ffi::{
    g_file_new_for_path, g_object_ref, g_object_unref, g_strfreev, webkit_user_content_filter_ref,
    webkit_user_content_filter_store_fetch_identifiers,
    webkit_user_content_filter_store_fetch_identifiers_finish,
    webkit_user_content_filter_store_load, webkit_user_content_filter_store_load_finish,
    webkit_user_content_filter_store_new, webkit_user_content_filter_store_remove,
    webkit_user_content_filter_store_save_from_file,
    webkit_user_content_filter_store_save_from_file_finish, webkit_user_content_filter_unref,
    GAsyncResult, GError, GObject, WebKitUserContentFilter, WebKitUserContentFilterStore,
};

use super::finish::{boxed, Finish};
use super::object::{connect, counted, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cpath, cstring, string, take_error, WebKitThread};

counted!(
    /// A compiled content blocker rule set.
    Filter(
        WebKitUserContentFilter,
        webkit_user_content_filter_ref,
        webkit_user_content_filter_unref
    )
);

object!(
    /// Where WebKit keeps the rule sets it compiled, by identifier.
    FilterStore(WebKitUserContentFilterStore)
);

/// A rule set loaded or compiled, or why not.
pub type Loaded = Result<Filter, String>;

struct LoadFinish(Loaded);
struct SaveFinish(Loaded);
struct IdentifiersFinish(Vec<String>);

/// The rule set a filter store's `_finish` function hands back, or the
/// error it set; loading and compiling finish alike.
type FilterFinishFn = unsafe extern "C" fn(
    *mut WebKitUserContentFilterStore,
    *mut GAsyncResult,
    *mut *mut GError,
) -> *mut WebKitUserContentFilter;

unsafe fn filter_finish(
    finish: FilterFinishFn,
    source: *mut GObject,
    result: *mut GAsyncResult,
) -> Loaded {
    let mut error = ptr::null_mut();
    let filter = unsafe { finish(source.cast(), result, &raw mut error) };
    match unsafe { Filter::owned(filter) } {
        Some(filter) => Ok(filter),
        None => Err(unsafe { take_error(error) }),
    }
}

impl Finish for LoadFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        Self(unsafe { filter_finish(webkit_user_content_filter_store_load_finish, source, result) })
    }
}

impl Finish for SaveFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        Self(unsafe {
            filter_finish(
                webkit_user_content_filter_store_save_from_file_finish,
                source,
                result,
            )
        })
    }
}

impl Finish for IdentifiersFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        let list = unsafe {
            webkit_user_content_filter_store_fetch_identifiers_finish(source.cast(), result)
        };
        let mut identifiers = Vec::new();
        if !list.is_null() {
            let mut at = list;
            unsafe {
                while !(*at).is_null() {
                    identifiers.extend(string(*at));
                    at = at.add(1);
                }
                g_strfreev(list);
            }
        }
        Self(identifiers)
    }
}

impl FilterStore {
    #[must_use]
    pub fn new(path: &Path) -> Self {
        WebKitThread::check();
        let path = cpath(path);
        never_null(unsafe { Self::owned(webkit_user_content_filter_store_new(path.as_ptr())) })
    }

    /// Loads the set compiled under `identifier`; `done` gets an error
    /// when there is none.
    pub fn load<F: FnOnce(Loaded) + 'static>(&self, identifier: &str, done: F) {
        let identifier = cstring(identifier);
        let (callback, data) = boxed(move |LoadFinish(loaded)| done(loaded));
        unsafe {
            webkit_user_content_filter_store_load(
                self.as_ptr(),
                identifier.as_ptr(),
                ptr::null_mut(),
                callback,
                data,
            );
        }
    }

    /// Compiles the JSON rules in `file` and keeps the result under
    /// `identifier`.
    pub fn save_from_file<F: FnOnce(Loaded) + 'static>(
        &self,
        identifier: &str,
        file: &Path,
        done: F,
    ) {
        let identifier = cstring(identifier);
        let path = cpath(file);
        let (callback, data) = boxed(move |SaveFinish(loaded)| done(loaded));
        unsafe {
            let file = g_file_new_for_path(path.as_ptr());
            webkit_user_content_filter_store_save_from_file(
                self.as_ptr(),
                identifier.as_ptr(),
                file,
                ptr::null_mut(),
                callback,
                data,
            );
            g_object_unref(file.cast());
        }
    }

    /// Lists every identifier the store holds.
    pub fn fetch_identifiers<F: FnOnce(Vec<String>) + 'static>(&self, done: F) {
        let (callback, data) = boxed(move |IdentifiersFinish(ids)| done(ids));
        unsafe {
            webkit_user_content_filter_store_fetch_identifiers(
                self.as_ptr(),
                ptr::null_mut(),
                callback,
                data,
            );
        }
    }

    /// Deletes the set under `identifier`, without waiting for it.
    pub fn remove(&self, identifier: &str) {
        let identifier = cstring(identifier);
        unsafe {
            webkit_user_content_filter_store_remove(
                self.as_ptr(),
                identifier.as_ptr(),
                ptr::null_mut(),
                None,
                ptr::null_mut(),
            );
        }
    }
}
