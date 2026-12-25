//! The signals that ask: `f`'s answer decides what WebKit does next.

use std::mem::ManuallyDrop;
use std::ptr;

use crate::{
    ffi::{
        gboolean, gpointer, WebKitFileChooserRequest, WebKitNavigationAction, WebKitNotification,
        WebKitPermissionRequest, WebKitPolicyDecision, WebKitPolicyDecisionType, WebKitWebView,
    },
    gbool, FileChooserRequest, Notification, PermissionRequest, PolicyDecision, WebView,
};

impl WebView {
    /// `create`: a page wants a popup. `f` returns the view to open it in,
    /// made with [`WebView::related`], or `None` to block it. WebKit takes
    /// a reference of its own to the view returned.
    pub fn on_create<F: Fn(&WebView) -> Option<WebView> + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView) -> Option<WebView>>(
            view: *mut WebKitWebView,
            _: *mut WebKitNavigationAction,
            data: gpointer,
        ) -> *mut WebKitWebView {
            match unsafe { (*(data as *const F))(&WebView::passing(view)) } {
                // The signal's return is transfer full: the reference the
                // closure's WebView held goes to WebKit instead of back.
                Some(new) => ManuallyDrop::new(new).as_ptr(),
                None => ptr::null_mut(),
            }
        }
        self.connect("create", trampoline::<F> as *const (), f);
    }

    /// `decide-policy`, with one of `WEBKIT_POLICY_DECISION_TYPE_*`; `f`
    /// returns `true` once it has decided, `false` to let WebKit.
    pub fn on_decide_policy<F>(&self, f: F)
    where
        F: Fn(&WebView, &PolicyDecision, WebKitPolicyDecisionType) -> bool + 'static,
    {
        unsafe extern "C" fn trampoline<
            F: Fn(&WebView, &PolicyDecision, WebKitPolicyDecisionType) -> bool,
        >(
            view: *mut WebKitWebView,
            decision: *mut WebKitPolicyDecision,
            kind: WebKitPolicyDecisionType,
            data: gpointer,
        ) -> gboolean {
            gbool(unsafe {
                (*(data as *const F))(
                    &WebView::passing(view),
                    &PolicyDecision::passing(decision),
                    kind,
                )
            })
        }
        self.connect("decide-policy", trampoline::<F> as *const (), f);
    }

    /// `permission-request`. The request is handed over for keeping, to be
    /// answered now or once the person has; `f` returns `true` when it
    /// will be answered, `false` to let WebKit deny it.
    pub fn on_permission_request<F: Fn(&WebView, PermissionRequest) -> bool + 'static>(
        &self,
        f: F,
    ) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, PermissionRequest) -> bool>(
            view: *mut WebKitWebView,
            request: *mut WebKitPermissionRequest,
            data: gpointer,
        ) -> gboolean {
            let request = unsafe { PermissionRequest::borrowed(request) }
                .expect("a signal never passes NULL");
            gbool(unsafe { (*(data as *const F))(&WebView::passing(view), request) })
        }
        self.connect("permission-request", trampoline::<F> as *const (), f);
    }

    /// `run-file-chooser`. The request is handed over for keeping; `f`
    /// returns `true` when it will be answered, `false` to let WebKit
    /// cancel it.
    pub fn on_run_file_chooser<F: Fn(&WebView, FileChooserRequest) -> bool + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, FileChooserRequest) -> bool>(
            view: *mut WebKitWebView,
            request: *mut WebKitFileChooserRequest,
            data: gpointer,
        ) -> gboolean {
            let request = unsafe { FileChooserRequest::borrowed(request) }
                .expect("a signal never passes NULL");
            gbool(unsafe { (*(data as *const F))(&WebView::passing(view), request) })
        }
        self.connect("run-file-chooser", trampoline::<F> as *const (), f);
    }

    /// `show-notification`, the notification handed over for keeping; `f`
    /// returns `true` when it was shown, `false` to let WebKit drop it.
    pub fn on_show_notification<F: Fn(&WebView, Notification) -> bool + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&WebView, Notification) -> bool>(
            view: *mut WebKitWebView,
            notification: *mut WebKitNotification,
            data: gpointer,
        ) -> gboolean {
            let notification = unsafe { Notification::borrowed(notification) }
                .expect("a signal never passes NULL");
            gbool(unsafe { (*(data as *const F))(&WebView::passing(view), notification) })
        }
        self.connect("show-notification", trampoline::<F> as *const (), f);
    }
}
