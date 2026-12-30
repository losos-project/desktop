//! The network session: where cookies and cache are kept, which cookies an
//! address gets, and the downloads started on it.

use std::path::Path;
use std::ptr;

use crate::ffi::{
    g_list_free, g_object_ref, g_object_unref, gpointer, soup_cookie_free, soup_cookie_get_name,
    soup_cookie_get_value, webkit_cookie_manager_get_cookies,
    webkit_cookie_manager_get_cookies_finish, webkit_network_session_download_uri,
    webkit_network_session_get_cookie_manager, webkit_network_session_new,
    webkit_network_session_new_ephemeral, webkit_network_session_set_itp_enabled,
    webkit_network_session_set_persistent_credential_storage_enabled, GAsyncResult, GObject,
    SoupCookie, WebKitDownload, WebKitNetworkSession,
};

use super::finish::{boxed, Finish};
use super::object::{connect, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cpath, cstring, gbool, string, take_error, Download, WebKitThread};

object!(
    /// Cookies, cache and credentials, shared by every view opened on it.
    NetworkSession(WebKitNetworkSession)
);

impl NetworkSession {
    /// A session whose data outlives the process, in `data` and `cache`.
    #[must_use]
    pub fn persistent(data: &Path, cache: &Path) -> Self {
        WebKitThread::check();
        let (data, cache) = (cpath(data), cpath(cache));
        never_null(unsafe {
            Self::owned(webkit_network_session_new(data.as_ptr(), cache.as_ptr()))
        })
    }

    /// A session that forgets everything with the process.
    #[must_use]
    pub fn ephemeral() -> Self {
        WebKitThread::check();
        never_null(unsafe { Self::owned(webkit_network_session_new_ephemeral()) })
    }

    /// Intelligent Tracking Prevention: third-party cookies and storage
    /// cut off for sites that only ever appear as trackers.
    pub fn set_itp_enabled(&self, enabled: bool) {
        unsafe { webkit_network_session_set_itp_enabled(self.as_ptr(), gbool(enabled)) }
    }

    pub fn set_persistent_credential_storage_enabled(&self, enabled: bool) {
        unsafe {
            webkit_network_session_set_persistent_credential_storage_enabled(
                self.as_ptr(),
                gbool(enabled),
            );
        }
    }

    /// `download-started`.
    pub fn on_download_started<F: Fn(&NetworkSession, &Download) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&NetworkSession, &Download)>(
            session: *mut WebKitNetworkSession,
            download: *mut WebKitDownload,
            data: gpointer,
        ) {
            unsafe {
                (*(data as *const F))(
                    &NetworkSession::passing(session),
                    &Download::passing(download),
                );
            }
        }
        self.connect("download-started", trampoline::<F> as *const (), f);
    }

    /// The cookies WebKit would send to `uri`, `HttpOnly` ones included.
    pub fn cookies<F: FnOnce(Vec<(String, String)>) + 'static>(&self, uri: &str, done: F) {
        let uri = cstring(uri);
        let (callback, data) = boxed(move |CookiesFinish(cookies)| done(cookies));
        unsafe {
            let manager = webkit_network_session_get_cookie_manager(self.as_ptr());
            webkit_cookie_manager_get_cookies(
                manager,
                uri.as_ptr(),
                ptr::null_mut(),
                callback,
                data,
            );
        }
    }

    /// Starts saving `uri` with WebKit, outside any page.
    #[must_use]
    pub fn download_uri(&self, uri: &str) -> Download {
        let uri = cstring(uri);
        never_null(unsafe {
            Download::owned(webkit_network_session_download_uri(
                self.as_ptr(),
                uri.as_ptr(),
            ))
        })
    }
}

/// The cookies for an address, as name and value.
struct CookiesFinish(Vec<(String, String)>);

impl Finish for CookiesFinish {
    unsafe fn finish(source: *mut GObject, result: *mut GAsyncResult) -> Self {
        let mut error = ptr::null_mut();
        let list = unsafe {
            webkit_cookie_manager_get_cookies_finish(source.cast(), result, &raw mut error)
        };
        if list.is_null() {
            // No cookies and an error look the same to a download: it is
            // asked for without any.
            if !error.is_null() {
                unsafe { take_error(error) };
            }
            return Self(Vec::new());
        }
        let mut cookies = Vec::new();
        let mut at = list;
        unsafe {
            while !at.is_null() {
                let cookie = (*at).data.cast::<SoupCookie>();
                cookies.push((
                    string(soup_cookie_get_name(cookie)).unwrap_or_default(),
                    string(soup_cookie_get_value(cookie)).unwrap_or_default(),
                ));
                soup_cookie_free(cookie);
                at = (*at).next;
            }
            g_list_free(list);
        }
        Self(cookies)
    }
}
