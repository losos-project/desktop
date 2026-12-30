//! What the PAM module, `pam_losos_login.so`, answers: the bridge at the
//! login screen. The calls to and from libpam are in src/losos-login-pam.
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

use std::path::Path;

use crate::{
    homed::{self, Known, Record},
    join::Joined,
    login::{self, Person},
    Error, JOINED_FILE,
};

pub use decide::{decide, Ask, Conversation, Decision, Homes};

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

/// The module's `auth`: `args` are the ones its line in the PAM stack gives
/// it, and `conv` is the person at the login screen.
pub fn authenticate(args: &[String], conv: &mut dyn Conversation) -> Decision {
    // Into the display manager's journal, under its own unit.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .without_time()
        .try_init();
    for dir in args.iter().filter_map(|arg| arg.strip_prefix("bin=")) {
        homed::use_bin(dir);
    }
    let joined = match Joined::load(Path::new(JOINED_FILE)) {
        Ok(joined) => joined,
        Err(e) => {
            tracing::error!(error = %e, "the joined box cannot be read");
            return Decision::StepAside;
        }
    };
    let mut ask = |j: &Joined, u: &str, p: &str, c: &mut dyn FnMut(&str) -> Option<String>| {
        login::sign_in(j, u, p, c)
    };
    decide(joined.as_ref(), conv, &System, &mut ask)
}
