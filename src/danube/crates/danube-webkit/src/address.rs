//! Where a web view is.

use super::{string, WebView};
use crate::ffi::{
    webkit_web_resource_get_uri, webkit_web_view_get_main_resource, webkit_web_view_get_uri,
};

impl WebView {
    /// The address of the load asked for last, which the page that runs may
    /// not be at yet.
    #[must_use]
    pub fn uri(&self) -> String {
        unsafe { string(webkit_web_view_get_uri(self.as_ptr())) }.unwrap_or_default()
    }

    /// The address its main resource came from, once there is one.
    #[must_use]
    pub fn main_resource_uri(&self) -> Option<String> {
        unsafe {
            let resource = webkit_web_view_get_main_resource(self.as_ptr());
            if resource.is_null() {
                return None;
            }
            string(webkit_web_resource_get_uri(resource))
        }
    }
}
