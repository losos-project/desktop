//! Requests for a URI scheme that Danube serves.

use crate::ffi::{
    g_error_free, g_error_new_literal, g_free, g_io_error_quark, g_memdup2,
    g_memory_input_stream_new_from_data, g_object_ref, g_object_unref, gsize,
    soup_message_headers_append, soup_message_headers_get_one, soup_message_headers_new,
    webkit_uri_scheme_request_finish_error, webkit_uri_scheme_request_finish_with_response,
    webkit_uri_scheme_request_get_http_headers, webkit_uri_scheme_request_get_uri,
    webkit_uri_scheme_request_get_web_view, webkit_uri_scheme_response_new,
    webkit_uri_scheme_response_set_content_type, webkit_uri_scheme_response_set_http_headers,
    webkit_uri_scheme_response_set_status, WebKitURISchemeRequest, SOUP_MESSAGE_HEADERS_RESPONSE,
};

use super::cstrings::signed_len;
use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};
use super::{cstring, string, WebView};

object!(
    /// One request for a URI of a scheme Danube serves.
    URISchemeRequest(WebKitURISchemeRequest)
);

impl URISchemeRequest {
    #[must_use]
    pub fn uri(&self) -> String {
        unsafe { string(webkit_uri_scheme_request_get_uri(self.as_ptr())) }.unwrap_or_default()
    }

    /// The view the request came from (its page, not necessarily the
    /// frame that asked).
    #[must_use]
    pub fn web_view(&self) -> Option<WebView> {
        unsafe { WebView::borrowed(webkit_uri_scheme_request_get_web_view(self.as_ptr())) }
    }

    /// The request's `name` header, when it has one.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<String> {
        let name = cstring(name);
        unsafe {
            let headers = webkit_uri_scheme_request_get_http_headers(self.as_ptr());
            if headers.is_null() {
                return None;
            }
            string(soup_message_headers_get_one(headers, name.as_ptr()))
        }
    }

    /// Answers with `body` and the headers given, `content_type` among
    /// them.
    pub fn finish(
        &self,
        status: u32,
        content_type: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) {
        unsafe {
            // GLib copies the body (g_memdup) and frees its copy with the
            // stream.
            let copy = g_memdup2(body.as_ptr().cast(), body.len() as gsize);
            let stream =
                g_memory_input_stream_new_from_data(copy, signed_len(body.len()), Some(g_free));
            let response = webkit_uri_scheme_response_new(stream, signed_len(body.len()));
            let reason = cstring(if status == 200 { "OK" } else { "Error" });
            webkit_uri_scheme_response_set_status(response, status, reason.as_ptr());
            let content_type = cstring(content_type);
            webkit_uri_scheme_response_set_content_type(response, content_type.as_ptr());
            let soup = soup_message_headers_new(SOUP_MESSAGE_HEADERS_RESPONSE);
            // Once headers are set, a script's `Response.headers` reads
            // them and not the content type above, and
            // `WebAssembly.instantiateStreaming` checks it there.
            let name = cstring("Content-Type");
            soup_message_headers_append(soup, name.as_ptr(), content_type.as_ptr());
            for (name, value) in headers {
                let (name, value) = (cstring(name), cstring(value));
                soup_message_headers_append(soup, name.as_ptr(), value.as_ptr());
            }
            webkit_uri_scheme_response_set_http_headers(response, soup);
            webkit_uri_scheme_request_finish_with_response(self.as_ptr(), response);
            g_object_unref(response.cast());
            g_object_unref(stream.cast());
        }
    }

    /// Fails the request with `message`.
    pub fn finish_error(&self, message: &str) {
        unsafe {
            let message = cstring(message);
            let error = g_error_new_literal(g_io_error_quark(), 1, message.as_ptr());
            webkit_uri_scheme_request_finish_error(self.as_ptr(), error);
            g_error_free(error);
        }
    }
}
