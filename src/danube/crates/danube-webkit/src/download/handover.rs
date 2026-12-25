//! What handing a download to aria2 needs (danube-engine): the response's
//! final address and size, the request's method and Referer, and a way to
//! stop WebKit's own transfer. The cookies WebKit would send are the
//! session's (`network_session.rs`).

use crate::{
    cstring,
    ffi::{
        gpointer, soup_message_headers_get_one, webkit_download_cancel,
        webkit_download_get_received_data_length, webkit_download_get_request,
        webkit_download_get_response, webkit_uri_request_get_http_headers,
        webkit_uri_request_get_http_method, webkit_uri_response_get_content_length,
        webkit_uri_response_get_uri, WebKitDownload,
    },
    string, Download,
};

impl Download {
    /// Stops it; WebKit then emits `failed` (cancelled) and `finished`.
    pub fn cancel(&self) {
        unsafe { webkit_download_cancel(self.as_ptr()) }
    }

    /// The address the response came from, after any redirects; empty
    /// before there is a response.
    #[must_use]
    pub fn response_uri(&self) -> String {
        unsafe {
            let response = webkit_download_get_response(self.as_ptr());
            if response.is_null() {
                return String::new();
            }
            string(webkit_uri_response_get_uri(response)).unwrap_or_default()
        }
    }

    /// The size the server gave, if it gave one.
    #[must_use]
    pub fn content_length(&self) -> Option<u64> {
        let length = unsafe {
            let response = webkit_download_get_response(self.as_ptr());
            if response.is_null() {
                return None;
            }
            webkit_uri_response_get_content_length(response)
        };
        (length > 0).then_some(length)
    }

    /// The request's HTTP method; WebKit leaves it unset for a plain GET.
    #[must_use]
    pub fn method(&self) -> String {
        let method = unsafe {
            let request = webkit_download_get_request(self.as_ptr());
            if request.is_null() {
                None
            } else {
                string(webkit_uri_request_get_http_method(request))
            }
        };
        method
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "GET".into())
    }

    /// One of the headers the request was sent with.
    #[must_use]
    pub fn request_header(&self, name: &str) -> Option<String> {
        let name = cstring(name);
        unsafe {
            let request = webkit_download_get_request(self.as_ptr());
            if request.is_null() {
                return None;
            }
            let headers = webkit_uri_request_get_http_headers(request);
            if headers.is_null() {
                return None;
            }
            string(soup_message_headers_get_one(headers, name.as_ptr()))
        }
    }

    /// Bytes saved so far.
    #[must_use]
    pub fn received(&self) -> u64 {
        unsafe { webkit_download_get_received_data_length(self.as_ptr()) }
    }

    /// `received-data`: more of it arrived.
    pub fn on_received<F: Fn(&Download) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Download)>(
            download: *mut WebKitDownload,
            _length: u64,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&Download::passing(download)) }
        }
        self.connect("received-data", trampoline::<F> as *const (), f);
    }
}
