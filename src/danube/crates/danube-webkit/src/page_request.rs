//! What a page asks for and Danube answers: where to go, what only the person
//! may grant, and files to upload.

use std::ffi::{c_char, CString};
use std::ptr;

use crate::ffi::{
    g_object_ref, g_object_unref, g_type_name_from_instance, webkit_file_chooser_request_cancel,
    webkit_file_chooser_request_get_mime_types, webkit_file_chooser_request_get_select_multiple,
    webkit_file_chooser_request_select_files, webkit_navigation_action_get_mouse_button,
    webkit_navigation_action_get_request, webkit_navigation_policy_decision_get_navigation_action,
    webkit_permission_request_allow, webkit_permission_request_deny,
    webkit_policy_decision_download, webkit_policy_decision_ignore,
    webkit_response_policy_decision_is_mime_type_supported, webkit_uri_request_get_uri,
    webkit_user_media_permission_is_for_audio_device,
    webkit_user_media_permission_is_for_display_device,
    webkit_user_media_permission_is_for_video_device, WebKitFileChooserRequest,
    WebKitNavigationAction, WebKitPermissionRequest, WebKitPolicyDecision,
};

use super::cstrings::strings;
use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};
use super::{cstring, string, FALSE};

object!(
    /// A navigation or response WebKit asks about before going on.
    PolicyDecision(WebKitPolicyDecision)
);

impl PolicyDecision {
    /// For a response decision (the signal's type says which): whether
    /// WebKit can show the content type.
    #[must_use]
    pub fn is_mime_type_supported(&self) -> bool {
        unsafe {
            webkit_response_policy_decision_is_mime_type_supported(self.as_ptr().cast()) != FALSE
        }
    }

    /// For a navigation decision: what started it.
    fn action(&self) -> *mut WebKitNavigationAction {
        unsafe { webkit_navigation_policy_decision_get_navigation_action(self.as_ptr().cast()) }
    }

    /// For a navigation decision: the mouse button that started it, 0 for
    /// none.
    #[must_use]
    pub fn mouse_button(&self) -> u32 {
        let action = self.action();
        if action.is_null() {
            0
        } else {
            unsafe { webkit_navigation_action_get_mouse_button(action) }
        }
    }

    /// For a navigation decision: where it goes.
    #[must_use]
    pub fn uri(&self) -> Option<String> {
        let action = self.action();
        if action.is_null() {
            return None;
        }
        unsafe {
            string(webkit_uri_request_get_uri(
                webkit_navigation_action_get_request(action),
            ))
        }
    }

    pub fn download(&self) {
        unsafe { webkit_policy_decision_download(self.as_ptr()) }
    }

    pub fn ignore(&self) {
        unsafe { webkit_policy_decision_ignore(self.as_ptr()) }
    }
}

object!(
    /// A page asking for something only the person may grant.
    PermissionRequest(WebKitPermissionRequest)
);

impl PermissionRequest {
    /// The request's `GObject` class, which names what it asks for
    /// (`permissions::Kind::from_type_name`).
    #[must_use]
    pub fn type_name(&self) -> String {
        unsafe { string(g_type_name_from_instance(self.as_ptr().cast())) }.unwrap_or_default()
    }

    /// For a user media request (`type_name` says so): whether it is for
    /// audio, video, and the screen.
    #[must_use]
    pub fn user_media(&self) -> (bool, bool, bool) {
        unsafe {
            let p = self.as_ptr().cast();
            (
                webkit_user_media_permission_is_for_audio_device(p) != FALSE,
                webkit_user_media_permission_is_for_video_device(p) != FALSE,
                webkit_user_media_permission_is_for_display_device(p) != FALSE,
            )
        }
    }

    pub fn allow(&self) {
        unsafe { webkit_permission_request_allow(self.as_ptr()) }
    }

    pub fn deny(&self) {
        unsafe { webkit_permission_request_deny(self.as_ptr()) }
    }
}

object!(
    /// A page's `<input type=file>` asking for files, kept until it is
    /// answered: dropping the last reference unanswered cancels it.
    FileChooserRequest(WebKitFileChooserRequest)
);

impl FileChooserRequest {
    /// The MIME types the input accepts, empty for any.
    #[must_use]
    pub fn mime_types(&self) -> Vec<String> {
        let list = unsafe { webkit_file_chooser_request_get_mime_types(self.as_ptr()) };
        unsafe { strings(list) }
    }

    #[must_use]
    pub fn select_multiple(&self) -> bool {
        unsafe { webkit_file_chooser_request_get_select_multiple(self.as_ptr()) != FALSE }
    }

    /// Answers with `paths`, which WebKit copies.
    pub fn select_files(&self, paths: &[String]) {
        let owned: Vec<CString> = paths.iter().map(|p| cstring(p)).collect();
        let mut pointers: Vec<*const c_char> = owned.iter().map(|s| s.as_ptr()).collect();
        pointers.push(ptr::null());
        unsafe { webkit_file_chooser_request_select_files(self.as_ptr(), pointers.as_ptr()) }
    }

    pub fn cancel(&self) {
        unsafe { webkit_file_chooser_request_cancel(self.as_ptr()) }
    }
}
