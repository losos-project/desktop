//! The signals that say what happened in a web view.

use std::ffi::c_char;

use crate::{
    ffi::{
        g_object_ref, g_object_unref, gboolean, gpointer, guint,
        webkit_hit_test_result_context_is_link, webkit_hit_test_result_get_link_uri,
        webkit_network_error_quark, webkit_policy_error_quark, GError, GParamSpec,
        WebKitHitTestResult, WebKitLoadEvent, WebKitWebProcessTerminationReason, WebKitWebView,
        WEBKIT_NETWORK_ERROR_CANCELLED,
        WEBKIT_POLICY_ERROR_FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE,
    },
    object::{connect, object, ManuallyDrop, NonNull, PhantomData},
    string, WebView, FALSE,
};

impl WebView {
    /// `notify::<property>`: `property` changed.
    pub fn on_notify<F: Fn(&WebView) + 'static>(&self, property: &str, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView)>(
            view: *mut WebKitWebView,
            _: *mut GParamSpec,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&WebView::passing(view)) }
        }
        self.connect(
            &format!("notify::{property}"),
            trampoline::<F> as *const (),
            f,
        );
    }

    /// `load-changed`, with one of `WEBKIT_LOAD_*`.
    pub fn on_load_changed<F: Fn(&WebView, WebKitLoadEvent) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, WebKitLoadEvent)>(
            view: *mut WebKitWebView,
            event: WebKitLoadEvent,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&WebView::passing(view), event) }
        }
        self.connect("load-changed", trampoline::<F> as *const (), f);
    }

    /// `load-failed`, with the address and the error's message, for a
    /// load that really failed: one cancelled by the next, or turned into
    /// a download, is not passed on. WebKit's own error page shows either
    /// way.
    pub fn on_load_failed<F: Fn(&WebView, String, String) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, String, String)>(
            view: *mut WebKitWebView,
            _: WebKitLoadEvent,
            uri: *const c_char,
            error: *mut GError,
            data: gpointer,
        ) -> gboolean {
            // The error belongs to the signal; read it, do not free it.
            let (domain, code, message) = unsafe {
                if error.is_null() {
                    (0, 0, None)
                } else {
                    ((*error).domain, (*error).code, string((*error).message))
                }
            };
            // WebKit's codes are declared unsigned, and GLib's error holds an int.
            let code = u32::try_from(code);
            let superseded = unsafe {
                (domain == webkit_network_error_quark()
                    && code == Ok(WEBKIT_NETWORK_ERROR_CANCELLED))
                    || (domain == webkit_policy_error_quark()
                        && code == Ok(WEBKIT_POLICY_ERROR_FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE))
            };
            if !superseded {
                let uri = unsafe { string(uri) }.unwrap_or_default();
                unsafe {
                    (*(data as *const F))(
                        &WebView::passing(view),
                        uri,
                        message.unwrap_or_default(),
                    );
                }
            }
            FALSE
        }
        self.connect("load-failed", trampoline::<F> as *const (), f);
    }

    /// `ready-to-show`: a popup has its first page and may be shown.
    pub fn on_ready_to_show<F: Fn(&WebView) + 'static>(&self, f: F) {
        self.connect("ready-to-show", plain::<F> as *const (), f);
    }

    /// `close`: the page asked to be closed.
    pub fn on_close<F: Fn(&WebView) + 'static>(&self, f: F) {
        self.connect("close", plain::<F> as *const (), f);
    }

    /// `web-process-terminated`: the page's process died.
    pub fn on_web_process_terminated<F: Fn(&WebView) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView)>(
            view: *mut WebKitWebView,
            _reason: WebKitWebProcessTerminationReason,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&WebView::passing(view)) }
        }
        self.connect("web-process-terminated", trampoline::<F> as *const (), f);
    }

    /// `mouse-target-changed`: the pointer is over something else.
    pub fn on_mouse_target_changed<F: Fn(&WebView, &HitTestResult) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, &HitTestResult)>(
            view: *mut WebKitWebView,
            result: *mut WebKitHitTestResult,
            _modifiers: guint,
            data: gpointer,
        ) {
            unsafe {
                (*(data as *const F))(&WebView::passing(view), &HitTestResult::passing(result));
            }
        }
        self.connect("mouse-target-changed", trampoline::<F> as *const (), f);
    }
}

/// The trampoline for a web view signal with no arguments of its own.
unsafe extern "C" fn plain<F: Fn(&WebView)>(view: *mut WebKitWebView, data: gpointer) {
    unsafe { (*(data as *const F))(&WebView::passing(view)) }
}

object!(
    /// What is under the pointer.
    HitTestResult(WebKitHitTestResult)
);

impl HitTestResult {
    /// The link's address when the pointer is over one.
    pub fn link_uri(&self) -> Option<String> {
        unsafe {
            if webkit_hit_test_result_context_is_link(self.as_ptr()) == FALSE {
                return None;
            }
            string(webkit_hit_test_result_get_link_uri(self.as_ptr()))
        }
    }
}
