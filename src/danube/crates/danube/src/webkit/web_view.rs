//! A web view: making one, loading a page in it and asking how that goes.

use std::ffi::c_char;
use std::ptr;

use crate::ffi::*;

use super::cstrings::StringList;
use super::object::*;
use super::{
    cstring, gbool, string, Display, Download, FindController, NetworkSession, Settings,
    UserContentManager, View, FALSE,
};

mod evaluate;
mod requests;
mod signals;

object!(
    /// One page, with its own web process.
    WebView(WebKitWebView)
);

impl WebView {
    /// A view on `display`, with `session`'s cookies, `settings` and
    /// `content`'s filters.
    pub fn new(
        display: &Display,
        session: &NetworkSession,
        settings: &Settings,
        content: &UserContentManager,
    ) -> Self {
        let (p_display, p_session, p_settings, p_content) = (
            c"display",
            c"network-session",
            c"settings",
            c"user-content-manager",
        );
        let view = unsafe {
            g_object_new(
                webkit_web_view_get_type(),
                p_display.as_ptr(),
                display.as_ptr(),
                p_session.as_ptr(),
                session.as_ptr(),
                p_settings.as_ptr(),
                settings.as_ptr(),
                p_content.as_ptr(),
                content.as_ptr(),
                ptr::null::<c_char>(),
            )
        };
        unsafe { Self::owned(view.cast()) }.expect("WebKit allocates or aborts")
    }

    /// A popup's view, which shares `related`'s process, display and
    /// session, and loads by itself.
    pub fn related(related: &WebView, settings: &Settings, content: &UserContentManager) -> Self {
        let (p_related, p_settings, p_content) =
            (c"related-view", c"settings", c"user-content-manager");
        let view = unsafe {
            g_object_new(
                webkit_web_view_get_type(),
                p_related.as_ptr(),
                related.as_ptr(),
                p_settings.as_ptr(),
                settings.as_ptr(),
                p_content.as_ptr(),
                content.as_ptr(),
                ptr::null::<c_char>(),
            )
        };
        unsafe { Self::owned(view.cast()) }.expect("WebKit allocates or aborts")
    }

    pub fn view(&self) -> View {
        unsafe { View::borrowed(webkit_web_view_get_wpe_view(self.as_ptr())) }
            .expect("a web view has a WPE view")
    }

    pub fn load_uri(&self, uri: &str) {
        let uri = cstring(uri);
        unsafe { webkit_web_view_load_uri(self.as_ptr(), uri.as_ptr()) }
    }

    pub fn go_back(&self) {
        unsafe { webkit_web_view_go_back(self.as_ptr()) }
    }

    pub fn go_forward(&self) {
        unsafe { webkit_web_view_go_forward(self.as_ptr()) }
    }

    pub fn reload(&self) {
        unsafe { webkit_web_view_reload(self.as_ptr()) }
    }

    pub fn stop_loading(&self) {
        unsafe { webkit_web_view_stop_loading(self.as_ptr()) }
    }

    pub fn title(&self) -> String {
        unsafe { string(webkit_web_view_get_title(self.as_ptr())) }.unwrap_or_default()
    }

    /// 0 to 1 while loading.
    pub fn estimated_load_progress(&self) -> f64 {
        unsafe { webkit_web_view_get_estimated_load_progress(self.as_ptr()) }
    }

    pub fn is_loading(&self) -> bool {
        unsafe { webkit_web_view_is_loading(self.as_ptr()) != FALSE }
    }

    pub fn can_go_back(&self) -> bool {
        unsafe { webkit_web_view_can_go_back(self.as_ptr()) != FALSE }
    }

    pub fn can_go_forward(&self) -> bool {
        unsafe { webkit_web_view_can_go_forward(self.as_ptr()) != FALSE }
    }

    /// Loaded over https with a certificate that checked out.
    pub fn is_secure(&self) -> bool {
        // WebKit reports the last connection, not the page's address: a
        // page that moved from https to http keeps its info.
        if !self.uri().starts_with("https://") {
            return false;
        }
        let mut certificate = ptr::null_mut();
        let mut errors: GTlsCertificateFlags = 0;
        let https =
            unsafe { webkit_web_view_get_tls_info(self.as_ptr(), &mut certificate, &mut errors) };
        https != FALSE && errors == 0
    }

    /// Silences the page's audio and video.
    pub fn set_muted(&self, muted: bool) {
        unsafe { webkit_web_view_set_is_muted(self.as_ptr(), gbool(muted)) }
    }

    /// The URL patterns this view's pages may fetch without CORS checks
    /// (an extension's host permissions).
    pub fn set_cors_allowlist(&self, patterns: &[String]) {
        let list = StringList::new(patterns);
        unsafe { webkit_web_view_set_cors_allowlist(self.as_ptr(), list.as_ptr()) }
    }

    /// Starts saving `uri`, as a page's own link would.
    pub fn download_uri(&self, uri: &str) -> Download {
        let uri = cstring(uri);
        unsafe { Download::owned(webkit_web_view_download_uri(self.as_ptr(), uri.as_ptr())) }
            .expect("WebKit allocates or aborts")
    }

    pub fn find_controller(&self) -> FindController {
        unsafe { FindController::borrowed(webkit_web_view_get_find_controller(self.as_ptr())) }
            .expect("a web view has a find controller")
    }

    /// Whether `other` is this same view.
    pub fn is(&self, other: &WebView) -> bool {
        self.as_ptr() == other.as_ptr()
    }
}
