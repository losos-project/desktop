//! A download of WebKit's: what it saves, where to, and how it ends.

use std::ffi::c_char;
use std::path::Path;

use crate::ffi::{
    g_object_ref, g_object_unref, gboolean, gpointer, webkit_download_get_destination,
    webkit_download_get_request, webkit_download_get_web_view, webkit_download_set_destination,
    webkit_uri_request_get_uri, GError, WebKitDownload,
};

use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};
use super::{cpath, gbool, string, WebView};

mod handover;

object!(
    /// A file being saved.
    Download(WebKitDownload)
);

impl Download {
    pub fn set_destination(&self, path: &Path) {
        let path = cpath(path);
        unsafe { webkit_download_set_destination(self.as_ptr(), path.as_ptr()) }
    }

    #[must_use]
    pub fn destination(&self) -> Option<String> {
        unsafe { string(webkit_download_get_destination(self.as_ptr())) }
    }

    /// `decide-destination`, with the name the server suggested; `f`
    /// returns `true` once it has set one.
    pub fn on_decide_destination<F: Fn(&Download, &str) -> bool + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Download, &str) -> bool>(
            download: *mut WebKitDownload,
            suggested: *const c_char,
            data: gpointer,
        ) -> gboolean {
            let suggested = unsafe { string(suggested) }.unwrap_or_default();
            gbool(unsafe { (*(data as *const F))(&Download::passing(download), &suggested) })
        }
        self.connect("decide-destination", trampoline::<F> as *const (), f);
    }

    /// `finished`.
    pub fn on_finished<F: Fn(&Download) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Download)>(
            download: *mut WebKitDownload,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&Download::passing(download)) }
        }
        self.connect("finished", trampoline::<F> as *const (), f);
    }

    /// `failed`, with the error's message.
    pub fn on_failed<F: Fn(&Download, String) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Download, String)>(
            download: *mut WebKitDownload,
            error: *mut GError,
            data: gpointer,
        ) {
            // The error belongs to the signal; read it, do not free it.
            let message = unsafe {
                if error.is_null() {
                    None
                } else {
                    string((*error).message)
                }
            };
            unsafe {
                (*(data as *const F))(&Download::passing(download), message.unwrap_or_default());
            }
        }
        self.connect("failed", trampoline::<F> as *const (), f);
    }

    /// The address being saved.
    #[must_use]
    pub fn uri(&self) -> String {
        unsafe {
            let request = webkit_download_get_request(self.as_ptr());
            if request.is_null() {
                return String::new();
            }
            string(webkit_uri_request_get_uri(request)).unwrap_or_default()
        }
    }

    /// The view whose page started it, if a page did.
    #[must_use]
    pub fn web_view(&self) -> Option<WebView> {
        unsafe { WebView::borrowed(webkit_download_get_web_view(self.as_ptr())) }
    }
}
