//! The PAM module, `pam_losos_login.so`: the bridge at the login screen.
//!
//! It goes before `pam_systemd_home` in the `derisk-login` and `login` stacks
//! (nixos/modules/company.nix), as `requisite` with `bin=` naming where
//! homectl and userdbctl are, and reads the password the way every module
//! after it will (`pam_get_authtok`), so the person types it once. Then:
//!
//! - on a computer nobody joined, for a local account, or for a name userdb
//!   gives to something that is not a home, it steps aside (`PAM_IGNORE`);
//! - LosOS Login accepting the password makes the company account, or
//!   brings its record up to date, and lets `pam_systemd_home` go on with the
//!   same password; a password changed at the box re-keys the home first,
//!   with the previous one, which only the person knows;
//! - LosOS Login refusing ends the login there (`PAM_AUTH_ERR`);
//! - LosOS Login out of reach steps aside for someone who has logged in
//!   here before, so homed's record decides with the password LosOS Login
//!   last accepted, and stops anyone else (`PAM_AUTHINFO_UNAVAIL`), since
//!   there is nothing here to check them against.

mod decide;
mod handle;

use std::{
    ffi::{c_char, c_int, CStr},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};

use crate::{
    homed::{self, Known, Record},
    join::Joined,
    login::{self, Person},
    Error, JOINED_FILE,
};

pub use decide::{decide, Ask, Conversation, Decision, Homes};
use handle::Handle;

#[allow(
    dead_code,
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    clippy::all,
    clippy::pedantic
)]
mod sys {
    include!(concat!(env!("OUT_DIR"), "/pam.rs"));
}

/// homed through homectl and userdbctl.
pub struct System;

impl Homes for System {
    fn lookup(&self, user: &str) -> Known {
        homed::lookup(user)
    }
    fn create(&self, person: &Person, joined: &Joined, password: &str) -> Result<(), Error> {
        homed::create(person, joined, password)
    }
    fn update(&self, record: &Record, person: &Person, joined: &Joined) -> Result<(), Error> {
        homed::update(record, person, joined)
    }
    fn authenticate(&self, user: &str, password: &str) -> bool {
        homed::authenticate(user, password)
    }
    fn passwd(&self, user: &str, old: &str, new: &str) -> Result<(), Error> {
        homed::passwd(user, old, new)
    }
}

impl Decision {
    fn code(self) -> c_int {
        match self {
            Decision::StepAside => sys::PAM_IGNORE,
            Decision::Ready => sys::PAM_SUCCESS,
            Decision::Refused => sys::PAM_AUTH_ERR,
            Decision::Unavailable => sys::PAM_AUTHINFO_UNAVAIL,
            Decision::Failed => sys::PAM_SYSTEM_ERR,
        }
    }
}

/// `auth`: the bridge. Panics become a system error, never an unwind
/// through libpam.
///
/// # Safety
/// Called by libpam with a live handle.
#[no_mangle]
pub unsafe extern "C" fn pam_sm_authenticate(
    pamh: *mut sys::pam_handle_t,
    _flags: c_int,
    arg_count: c_int,
    args: *const *const c_char,
) -> c_int {
    catch_unwind(AssertUnwindSafe(|| {
        // Into the display manager's journal, under its own unit.
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_ansi(false)
            .without_time()
            .try_init();
        for i in 0..usize::try_from(arg_count).unwrap_or(0) {
            // SAFETY: libpam passes arg_count NUL-terminated strings.
            let arg = unsafe { CStr::from_ptr(*args.add(i)) }.to_string_lossy();
            if let Some(dir) = arg.strip_prefix("bin=") {
                homed::use_bin(dir);
            }
        }
        let mut handle = Handle(pamh);
        let joined = match Joined::load(Path::new(JOINED_FILE)) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!(error = %e, "the joined box cannot be read");
                return Decision::StepAside.code();
            }
        };
        let mut ask = |j: &Joined, u: &str, p: &str, c: &mut dyn FnMut(&str) -> Option<String>| {
            login::sign_in(j, u, p, c)
        };
        decide(joined.as_ref(), &mut handle, &System, &mut ask).code()
    }))
    .unwrap_or(sys::PAM_SYSTEM_ERR)
}

/// `auth`'s second half: nothing to set, `pam_systemd_home` does it.
///
/// # Safety
/// Called by libpam.
#[no_mangle]
pub unsafe extern "C" fn pam_sm_setcred(
    _pamh: *mut sys::pam_handle_t,
    _flags: c_int,
    _argc: c_int,
    _argv: *const *const c_char,
) -> c_int {
    sys::PAM_IGNORE
}
