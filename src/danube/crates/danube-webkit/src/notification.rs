//! A notification from a page.

use crate::ffi::*;

use super::object::*;
use super::string;

object!(
    /// A notification a page asked to show.
    Notification(WebKitNotification)
);

impl Notification {
    pub fn title(&self) -> String {
        unsafe { string(webkit_notification_get_title(self.as_ptr())) }.unwrap_or_default()
    }

    pub fn body(&self) -> String {
        unsafe { string(webkit_notification_get_body(self.as_ptr())) }.unwrap_or_default()
    }

    /// The page's tag for it: a new notification with the same tag
    /// replaces the old one.
    pub fn tag(&self) -> Option<String> {
        unsafe { string(webkit_notification_get_tag(self.as_ptr())) }.filter(|t| !t.is_empty())
    }

    /// The person clicked it: the page's `onclick` runs.
    pub fn clicked(&self) {
        unsafe { webkit_notification_clicked(self.as_ptr()) }
    }

    /// The person dismissed it: the page's `onclose` runs.
    pub fn close(&self) {
        unsafe { webkit_notification_close(self.as_ptr()) }
    }

    /// `closed`: the page closed it, or [`Self::close`] did.
    pub fn on_closed<F: Fn(&Notification) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Notification)>(
            notification: *mut WebKitNotification,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&Notification::passing(notification)) }
        }
        self.connect("closed", trampoline::<F> as *const (), f);
    }
}
