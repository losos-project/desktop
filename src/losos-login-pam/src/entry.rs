//! What libpam calls.

use std::{
    ffi::{c_char, c_int, CStr},
    panic::{catch_unwind, AssertUnwindSafe},
};

use losos_login_bridge::pam::{authenticate, Decision};

use crate::{handle::Handle, sys};

/// What a function of the module answers libpam.
struct Answer(c_int);

impl From<Decision> for Answer {
    fn from(decision: Decision) -> Self {
        Self(match decision {
            Decision::StepAside => sys::PAM_IGNORE,
            Decision::Ready => sys::PAM_SUCCESS,
            Decision::Refused => sys::PAM_AUTH_ERR,
            Decision::Unavailable => sys::PAM_AUTHINFO_UNAVAIL,
            Decision::Failed => sys::PAM_SYSTEM_ERR,
        })
    }
}

impl Answer {
    /// The code `decide` answers with. A panic is a system error, because
    /// libpam is C and an unwind must not reach it.
    fn of(decide: impl FnOnce() -> Decision) -> c_int {
        catch_unwind(AssertUnwindSafe(decide))
            .map_or(sys::PAM_SYSTEM_ERR, |decision| Self::from(decision).0)
    }
}

/// The module, as libpam sees it.
struct Module;

impl Module {
    /// Copies the arguments of the module's line in the PAM stack.
    ///
    /// # Safety
    /// `args` points to `count` NUL-terminated strings, or `count` is not
    /// positive.
    unsafe fn arguments(count: c_int, args: *const *const c_char) -> Vec<String> {
        (0..usize::try_from(count).unwrap_or(0))
            .map(|i| {
                // SAFETY: `i` is below `count`, so the caller promises a string.
                unsafe { CStr::from_ptr(*args.add(i)) }
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    /// `auth`: the bridge.
    ///
    /// # Safety
    /// Called by libpam, with its live handle and the arguments it counted.
    #[no_mangle]
    unsafe extern "C" fn pam_sm_authenticate(
        pamh: *mut sys::pam_handle_t,
        _flags: c_int,
        arg_count: c_int,
        args: *const *const c_char,
    ) -> c_int {
        Answer::of(|| {
            // SAFETY: libpam passes `arg_count` NUL-terminated strings.
            let args = unsafe { Self::arguments(arg_count, args) };
            // SAFETY: libpam's handle outlives this call, and is only used by it.
            let Some(mut handle) = (unsafe { Handle::new(pamh) }) else {
                return Decision::Failed;
            };
            authenticate(&args, &mut handle)
        })
    }

    /// `auth`'s second half: nothing to set, `pam_systemd_home` does it.
    #[no_mangle]
    extern "C" fn pam_sm_setcred(
        _pamh: *mut sys::pam_handle_t,
        _flags: c_int,
        _arg_count: c_int,
        _args: *const *const c_char,
    ) -> c_int {
        sys::PAM_IGNORE
    }
}

#[cfg(test)]
mod tests;
