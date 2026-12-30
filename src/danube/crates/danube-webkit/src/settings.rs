//! What pages may do, and the User-Agent they send.

use std::ffi::c_char;
use std::ptr;

use crate::ffi::{
    g_object_new, g_object_ref, g_object_unref, webkit_settings_get_type,
    webkit_settings_get_user_agent, webkit_settings_set_user_agent,
    webkit_settings_set_user_agent_with_application_details, WebKitSettings,
};

use super::object::{connect, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cstring, gbool, string, WebKitThread, FALSE};

object!(
    /// What pages may do, shared by every view.
    Settings(WebKitSettings)
);

impl Settings {
    /// Settings with WebKit's developer tools and local-file loopholes
    /// shut: no inspector, no file:// page reading other files or any
    /// origin, no top-level navigation to a data: URL. Those are WebKit's
    /// defaults too, set here so a release that changed one does not
    /// change Danube. `popups` lets a page's script open windows without
    /// a click, and `console` writes the console to stdout, which with no
    /// developer tools is the only place it is seen.
    #[must_use]
    pub fn new(popups: bool, console: bool) -> Self {
        WebKitThread::check();
        let settings = unsafe {
            g_object_new(
                webkit_settings_get_type(),
                c"enable-developer-extras".as_ptr(),
                FALSE,
                c"enable-write-console-messages-to-stdout".as_ptr(),
                gbool(console),
                c"javascript-can-open-windows-automatically".as_ptr(),
                gbool(popups),
                c"allow-file-access-from-file-urls".as_ptr(),
                FALSE,
                c"allow-universal-access-from-file-urls".as_ptr(),
                FALSE,
                c"allow-top-navigation-to-data-urls".as_ptr(),
                FALSE,
                ptr::null::<c_char>(),
            )
        };
        never_null(unsafe { Self::owned(settings.cast()) })
    }

    /// Names the application in WebKit's own User-Agent string.
    pub fn set_application(&self, name: &str, version: &str) {
        let (name, version) = (cstring(name), cstring(version));
        unsafe {
            webkit_settings_set_user_agent_with_application_details(
                self.as_ptr(),
                name.as_ptr(),
                version.as_ptr(),
            );
        }
    }

    #[must_use]
    pub fn user_agent(&self) -> String {
        unsafe { string(webkit_settings_get_user_agent(self.as_ptr())) }.unwrap_or_default()
    }

    pub fn set_user_agent(&self, agent: &str) {
        let agent = cstring(agent);
        unsafe { webkit_settings_set_user_agent(self.as_ptr(), agent.as_ptr()) }
    }
}
