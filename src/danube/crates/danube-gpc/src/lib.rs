//! Danube's web process extension: Global Privacy Control, for every page.
//!
//! WPE WebKit 2.54 has no setting for Global Privacy Control (2.56 adds
//! `WebKitWebsitePolicies:global-privacy-control`, and this extension can
//! go when the Danube machine's WebKit has it). So each web process loads
//! this library, which does the two halves of the signal itself:
//!
//! - `Sec-GPC: 1` goes into every request the page sends, subresources and
//!   redirects included, through the page's `send-request` signal;
//! - `navigator.globalPrivacyControl` is `true` in every frame, defined
//!   when WebKit clears a frame's window object, before any script of the
//!   page runs.
//!
//! Danube loads it only while `privacy.gpc` is on (docs/danube.md).

mod ffi;

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr;

use ffi::{
    g_object_unref, g_signal_connect_data, jsc_context_evaluate, jsc_context_get_exception,
    jsc_exception_get_message, soup_message_headers_replace,
    webkit_frame_get_js_context_for_script_world, webkit_script_world_get_default,
    webkit_uri_request_get_http_headers, GCallback, WebKitFrame, WebKitScriptWorld,
    WebKitURIRequest, WebKitURIResponse, WebKitWebPage, WebKitWebProcessExtension,
};

/// Defines the getter on `Navigator.prototype` as WebIDL does for an
/// attribute: enumerable, configurable, and without a setter.
const SCRIPT: &CStr = c"Object.defineProperty(Navigator.prototype, 'globalPrivacyControl', \
    { get() { return true; }, enumerable: true, configurable: true });";

/// `WebKitWebProcessExtension::page-created`'s handler.
type Created =
    unsafe extern "C" fn(*mut WebKitWebProcessExtension, *mut WebKitWebPage, *mut c_void);
/// `WebKitWebPage::send-request`'s.
type Sending = unsafe extern "C" fn(
    *mut WebKitWebPage,
    *mut WebKitURIRequest,
    *mut WebKitURIResponse,
    *mut c_void,
) -> c_int;
/// `WebKitScriptWorld::window-object-cleared`'s.
type Cleared =
    unsafe extern "C" fn(*mut WebKitScriptWorld, *mut WebKitWebPage, *mut WebKitFrame, *mut c_void);
/// What `g_signal_connect_data` takes any of them as.
type Handler = unsafe extern "C" fn();

/// The signals this extension connects to, and what each does.
struct Gpc;

impl Gpc {
    /// Connects `handler` to `signal` on `instance`.
    ///
    /// # Safety
    /// `instance` is a live `GObject` and `handler` has the signal's
    /// signature.
    unsafe fn connect(instance: *mut c_void, signal: &'static [u8], handler: GCallback) {
        // SAFETY: the caller's; `signal` ends in NUL.
        unsafe {
            g_signal_connect_data(
                instance,
                signal.as_ptr().cast::<c_char>(),
                handler,
                ptr::null_mut(),
                None,
                0,
            );
        }
    }

    /// A page was created in this web process: sign its requests.
    unsafe extern "C" fn page_created(
        _: *mut WebKitWebProcessExtension,
        page: *mut WebKitWebPage,
        _: *mut c_void,
    ) {
        // SAFETY: `send_request` has `send-request`'s signature.
        unsafe {
            let handler = std::mem::transmute::<Sending, Handler>(Self::send_request);
            Self::connect(page.cast(), b"send-request\0", Some(handler));
        }
    }

    /// A request is about to leave: it carries the signal. FALSE lets it go.
    unsafe extern "C" fn send_request(
        _: *mut WebKitWebPage,
        request: *mut WebKitURIRequest,
        _: *mut WebKitURIResponse,
        _: *mut c_void,
    ) -> c_int {
        // SAFETY: WebKit passes a live request; the headers are null for a
        // scheme that is not HTTP, which has nothing to sign.
        unsafe {
            let headers = webkit_uri_request_get_http_headers(request);
            if !headers.is_null() {
                soup_message_headers_replace(headers, c"Sec-GPC".as_ptr(), c"1".as_ptr());
            }
        }
        0
    }

    /// A frame's window object was made: the page sees the signal.
    unsafe extern "C" fn cleared(
        world: *mut WebKitScriptWorld,
        _: *mut WebKitWebPage,
        frame: *mut WebKitFrame,
        _: *mut c_void,
    ) {
        // SAFETY: the context is ours to release; the result and the
        // exception are owned by it and by WebKit.
        unsafe {
            let context = webkit_frame_get_js_context_for_script_world(frame, world);
            if context.is_null() {
                return;
            }
            // -1: as long as its NUL says.
            let value = jsc_context_evaluate(context, SCRIPT.as_ptr(), -1);
            let exception = jsc_context_get_exception(context);
            if !exception.is_null() {
                let message = jsc_exception_get_message(exception);
                // NULL when the exception has none it can give as text.
                if !message.is_null() {
                    eprintln!("danube-gpc: {}", CStr::from_ptr(message).to_string_lossy());
                }
            }
            if !value.is_null() {
                g_object_unref(value.cast());
            }
            g_object_unref(context.cast());
        }
    }
}

/// WebKit's entry point for a web process extension, called once in each
/// web process before its first page.
///
/// # Safety
/// Called by WebKit with its live extension object.
#[no_mangle]
pub unsafe extern "C" fn webkit_web_process_extension_initialize(
    extension: *mut WebKitWebProcessExtension,
) {
    // SAFETY: each handler has its signal's signature, and the default
    // script world is the one pages' own scripts run in.
    unsafe {
        let created = std::mem::transmute::<Created, Handler>(Gpc::page_created);
        Gpc::connect(extension.cast(), b"page-created\0", Some(created));
        let cleared = std::mem::transmute::<Cleared, Handler>(Gpc::cleared);
        Gpc::connect(
            webkit_script_world_get_default().cast(),
            b"window-object-cleared\0",
            Some(cleared),
        );
    }
}
