//! Running JavaScript in a page from here.

use std::ptr;

use crate::{
    cstrings::{signed_len, world, world_ptr},
    ffi::{
        g_free, g_object_unref, jsc_value_to_json, webkit_web_view_evaluate_javascript,
        webkit_web_view_evaluate_javascript_finish, GAsyncResult, GObject,
    },
    finish::{boxed, Finish},
    string, take_error, WebView,
};

/// What a script evaluated in a page came to.
pub type Evaluated = Result<String, String>;

struct EvaluateFinish(Evaluated);

impl Finish for EvaluateFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        let mut error = ptr::null_mut();
        let value = unsafe {
            webkit_web_view_evaluate_javascript_finish(source.cast(), result, &raw mut error)
        };
        if value.is_null() {
            return Self(Err(unsafe { take_error(error) }));
        }
        let json = unsafe {
            let s = jsc_value_to_json(value, 0);
            let json = string(s).unwrap_or_default();
            g_free(s.cast());
            g_object_unref(value.cast());
            json
        };
        Self(Ok(json))
    }
}

impl WebView {
    /// Runs `script` in the main frame, in `world_name` (the page's own
    /// when `None`); `done`, when given, gets the result as JSON.
    pub fn evaluate(
        &self,
        script: &str,
        world_name: Option<&str>,
        done: Option<Box<dyn FnOnce(Evaluated)>>,
    ) {
        let world_name = world(world_name);
        let (callback, data) = match done {
            Some(done) => boxed(move |EvaluateFinish(result)| done(result)),
            None => (None, ptr::null_mut()),
        };
        unsafe {
            webkit_web_view_evaluate_javascript(
                self.as_ptr(),
                script.as_ptr().cast(),
                signed_len(script.len()),
                world_ptr(world_name.as_deref()),
                ptr::null(),
                ptr::null_mut(),
                callback,
                data,
            );
        }
    }
}
