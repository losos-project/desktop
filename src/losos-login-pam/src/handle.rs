//! Talking to the person through libpam's handle.

use std::{
    ffi::{c_char, c_int, CStr, CString},
    marker::PhantomData,
    ptr::{self, NonNull},
};

use losos_login_bridge::pam::Conversation;

use crate::{answer::Typed, sys};

/// A PAM handle, for as long as the call it came with.
pub(crate) struct Handle<'call> {
    pamh: NonNull<sys::pam_handle_t>,
    call: PhantomData<&'call mut sys::pam_handle_t>,
}

impl Handle<'_> {
    /// Wraps the handle libpam passed, unless it is null.
    ///
    /// # Safety
    /// `pamh` is null, or a live handle that nothing else uses for the
    /// lifetime the caller picks.
    pub(crate) unsafe fn new(pamh: *mut sys::pam_handle_t) -> Option<Self> {
        Some(Self {
            pamh: NonNull::new(pamh)?,
            call: PhantomData,
        })
    }

    fn prompt(&mut self, style: c_int, text: &str) -> Option<String> {
        let text = CString::new(text.replace('\0', "")).ok()?;
        let mut response: *mut c_char = ptr::null_mut();
        // SAFETY: the handle is live, and "%s" takes the text, a C string,
        // as its one argument.
        let rc = unsafe {
            sys::pam_prompt(
                self.pamh.as_ptr(),
                style,
                &raw mut response,
                c"%s".as_ptr(),
                text.as_ptr(),
            )
        };
        if rc != sys::PAM_SUCCESS {
            return None;
        }
        // SAFETY: after a success the response is null, or a string from
        // malloc that is the caller's to free.
        unsafe { Typed::take(response) }.map(|typed| typed.text())
    }

    /// A copy of a string that is PAM's own, if the call that asked for it
    /// succeeded.
    ///
    /// # Safety
    /// After `PAM_SUCCESS`, `text` is null or a NUL-terminated string.
    unsafe fn copied(rc: c_int, text: *const c_char) -> Option<String> {
        if rc != sys::PAM_SUCCESS || text.is_null() {
            return None;
        }
        // SAFETY: the caller promises a string.
        Some(
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned(),
        )
    }
}

impl Conversation for Handle<'_> {
    fn user(&mut self) -> Option<String> {
        let mut user: *const c_char = ptr::null();
        // SAFETY: the handle is live, and a null prompt is PAM's own.
        let rc = unsafe { sys::pam_get_user(self.pamh.as_ptr(), &raw mut user, ptr::null()) };
        // SAFETY: PAM keeps the name until the handle's next call.
        unsafe { Self::copied(rc, user) }
    }

    fn password(&mut self) -> Option<String> {
        let mut token: *const c_char = ptr::null();
        // SAFETY: as for the user. PAM keeps the token as PAM_AUTHTOK, where
        // pam_systemd_home finds it.
        let rc = unsafe {
            sys::pam_get_authtok(
                self.pamh.as_ptr(),
                sys::PAM_AUTHTOK,
                &raw mut token,
                ptr::null(),
            )
        };
        // SAFETY: as for the user.
        unsafe { Self::copied(rc, token) }
    }

    fn ask(&mut self, prompt: &str, shown: bool) -> Option<String> {
        let style = if shown {
            sys::PAM_PROMPT_ECHO_ON
        } else {
            sys::PAM_PROMPT_ECHO_OFF
        };
        self.prompt(style, prompt)
    }

    fn tell(&mut self, message: &str, error: bool) {
        let style = if error {
            sys::PAM_ERROR_MSG
        } else {
            sys::PAM_TEXT_INFO
        };
        let _ = self.prompt(style, message);
    }
}

#[cfg(test)]
mod tests;
