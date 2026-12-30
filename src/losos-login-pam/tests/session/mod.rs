//! A login through the real libpam, with one PAM stack in a directory of
//! its own and a screen that answers from a list.

use std::{
    ffi::{c_int, c_void, CStr, CString},
    fs,
    path::PathBuf,
    process, ptr,
};

use crate::sys;

/// What was shown, and what is typed next.
#[derive(Default)]
pub struct Screen {
    pub shown: Vec<(c_int, String)>,
    pub typed: Vec<&'static CStr>,
}

/// libpam's handle, with what it points at.
pub struct Session {
    pub pamh: *mut sys::pam_handle_t,
    screen: *mut Screen,
    stack: PathBuf,
}

impl Session {
    /// Starts a login of `user`, where `stack` is the service's whole file.
    pub fn start(stack: &str, user: Option<&CStr>, typed: Vec<&'static CStr>) -> Self {
        let screen = Box::into_raw(Box::new(Screen {
            typed,
            ..Screen::default()
        }));
        // No other session of this process has its screen there.
        let name = format!("losos-login-pam-{}-{screen:p}", process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("test-login"), stack).unwrap();
        let conversation = sys::pam_conv {
            conv: Some(converse),
            appdata_ptr: screen.cast::<c_void>(),
        };
        let confdir = CString::new(dir.to_str().unwrap()).unwrap();
        let mut pamh = ptr::null_mut();
        // SAFETY: C strings that libpam copies, as it does `conversation`;
        // `screen` lives until `drop`.
        let rc = unsafe {
            sys::pam_start_confdir(
                c"test-login".as_ptr(),
                user.map_or(ptr::null(), CStr::as_ptr),
                &raw const conversation,
                confdir.as_ptr(),
                &raw mut pamh,
            )
        };
        assert_eq!(rc, sys::PAM_SUCCESS);
        Self {
            pamh,
            screen,
            stack: dir,
        }
    }

    pub fn screen(&self) -> &Screen {
        // SAFETY: alive until `drop`, and libpam writes to it only in a call.
        unsafe { &*self.screen }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // While the screen's place, which names it, is still taken.
        let _ = fs::remove_dir_all(&self.stack);
        // SAFETY: ended once, before its screen goes.
        unsafe {
            sys::pam_end(self.pamh, sys::PAM_SUCCESS);
            drop(Box::from_raw(self.screen));
        }
    }
}

/// Shows one message, and types the next answer to a prompt.
unsafe extern "C" fn converse(
    _count: c_int,
    messages: *mut *const sys::pam_message,
    responses: *mut *mut sys::pam_response,
    screen: *mut c_void,
) -> c_int {
    // SAFETY: `start` passed a Screen, and pam_prompt asks one at a time.
    let (screen, message) = unsafe { (&mut *screen.cast::<Screen>(), &**messages) };
    // SAFETY: libpam's own text.
    let text = unsafe { CStr::from_ptr(message.msg) };
    screen
        .shown
        .push((message.msg_style, text.to_string_lossy().into_owned()));
    let asked = matches!(
        message.msg_style,
        sys::PAM_PROMPT_ECHO_ON | sys::PAM_PROMPT_ECHO_OFF
    );
    if asked && screen.typed.is_empty() {
        return sys::PAM_CONV_ERR;
    }
    // SAFETY: libpam frees both allocations.
    unsafe {
        let response = libc::calloc(1, size_of::<sys::pam_response>()).cast::<sys::pam_response>();
        if asked {
            (*response).resp = libc::strdup(screen.typed.remove(0).as_ptr());
        }
        *responses = response;
    }
    sys::PAM_SUCCESS
}
