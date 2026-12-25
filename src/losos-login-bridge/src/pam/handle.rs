//! Talking to the person through libpam's handle.

use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    ptr,
};

use super::{sys, Conversation};

/// A PAM handle, for as long as the call it came with.
pub(super) struct Handle(pub(super) *mut sys::pam_handle_t);

impl Handle {
    fn prompt(&self, style: u32, text: &str) -> Option<String> {
        let text = CString::new(text.replace('\0', "")).ok()?;
        let mut response: *mut c_char = ptr::null_mut();
        // SAFETY: the handle is the one PAM passed this call; "%s" makes
        // the text a plain argument; a response PAM sets is malloc'ed and
        // ours to free.
        let rc = unsafe {
            sys::pam_prompt(
                self.0,
                style as c_int,
                &mut response,
                c"%s".as_ptr(),
                text.as_ptr(),
            )
        };
        if rc != sys::PAM_SUCCESS as c_int || response.is_null() {
            return None;
        }
        // SAFETY: as above, a NUL-terminated string PAM allocated.
        let answer = unsafe { CStr::from_ptr(response) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: freed once, by its owner.
        unsafe { libc::free(response.cast::<c_void>()) };
        Some(answer)
    }
}

impl Conversation for Handle {
    fn user(&mut self) -> Option<String> {
        let mut user: *const c_char = ptr::null();
        // SAFETY: PAM owns the string it points `user` at, for the call.
        let rc = unsafe { sys::pam_get_user(self.0, &mut user, ptr::null()) };
        if rc != sys::PAM_SUCCESS as c_int || user.is_null() {
            return None;
        }
        // SAFETY: as above.
        Some(
            unsafe { CStr::from_ptr(user) }
                .to_string_lossy()
                .into_owned(),
        )
    }

    fn password(&mut self) -> Option<String> {
        let mut token: *const c_char = ptr::null();
        // SAFETY: as for the user; PAM keeps the token as PAM_AUTHTOK,
        // where pam_systemd_home finds it.
        let rc = unsafe {
            sys::pam_get_authtok(self.0, sys::PAM_AUTHTOK as c_int, &mut token, ptr::null())
        };
        if rc != sys::PAM_SUCCESS as c_int || token.is_null() {
            return None;
        }
        // SAFETY: as above.
        Some(
            unsafe { CStr::from_ptr(token) }
                .to_string_lossy()
                .into_owned(),
        )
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
