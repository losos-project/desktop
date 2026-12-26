//! A notification from a page.

use crate::ffi::{
    g_object_ref, g_object_unref, gpointer, webkit_notification_clicked, webkit_notification_close,
    webkit_notification_get_body, webkit_notification_get_tag, webkit_notification_get_title,
    WebKitNotification,
};

use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};
use super::string;

object!(
    /// A notification a page asked to show.
    Notification(WebKitNotification)
);

impl Notification {
    #[must_use]
    pub fn title(&self) -> String {
        unsafe { string(webkit_notification_get_title(self.as_ptr())) }.unwrap_or_default()
    }

    #[must_use]
    pub fn body(&self) -> String {
        unsafe { string(webkit_notification_get_body(self.as_ptr())) }.unwrap_or_default()
    }

    /// The page's tag for it: a new notification with the same tag
    /// replaces the old one.
    #[must_use]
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
