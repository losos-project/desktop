//! The homed side of the bridge: company accounts as systemd-homed records,
//! through `homectl`, as derisk's Setup and Users pages make every other
//! account here (docs/users.md).
//!
//! A company account is a homed record whose realm is the joined company's
//! ([`crate::join::Joined::realm`]). The bridge owns three things of it:
//! the real name and e-mail, which follow LosOS Login; `wheel`, which
//! follows the administrator groups; and whether it is locked. Every other
//! group, and everything the person sets up themselves, stays theirs.

mod args;
mod homectl;
mod record;
#[cfg(test)]
mod tests;

use crate::{join::Joined, login::Person, Error};

pub use args::{create_args, device_groups, groups, update_args, DEVICE_GROUPS};
#[cfg(test)]
pub(crate) use homectl::asks_again;
pub(crate) use homectl::homectl;
pub use homectl::use_bin;
pub(crate) use record::userdb;
pub use record::{lookup, Known, Record};

/// The group an administrator is in, which polkit, and through it
/// `losos-system`, asks about.
pub const ADMIN_GROUP: &str = "wheel";

/// Makes the company account `person`, with `password` as homed's.
///
/// # Errors
/// When homectl cannot be run, refuses or takes too long.
pub fn create(person: &Person, joined: &Joined, password: &str) -> Result<(), Error> {
    let groups = device_groups(&std::fs::read_to_string("/etc/group").unwrap_or_default());
    homectl(
        &create_args(person, joined, &groups),
        &[("NEWPASSWORD", password)],
    )
}

/// Brings `record` in line with `person`, through homed's own copy of it: the
/// home area opens after the login, and homed then writes the copy into it.
///
/// # Errors
/// When homectl cannot be run, refuses or takes too long.
pub fn update(record: &Record, person: &Person, joined: &Joined) -> Result<(), Error> {
    let args = update_args(record, person, joined);
    if args.is_empty() {
        return Ok(());
    }
    homectl(&args, &[])
}

/// Whether `password` opens `user`'s home.
#[must_use]
pub fn authenticate(user: &str, password: &str) -> bool {
    homectl(
        &["authenticate".to_owned(), user.to_owned()],
        &[("PASSWORD", password)],
    )
    .is_ok()
}

/// Re-keys `user`'s home from `old` to `new`.
///
/// # Errors
/// When homectl cannot be run, refuses or takes too long.
pub fn passwd(user: &str, old: &str, new: &str) -> Result<(), Error> {
    homectl(
        &["passwd".to_owned(), user.to_owned()],
        &[("PASSWORD", old), ("NEWPASSWORD", new)],
    )
}

/// Locks or unlocks `user`'s account for logging in, through homed's copy
/// of the record, so it holds whether or not their home is open.
///
/// # Errors
/// When homectl cannot be run, refuses or takes too long.
pub fn set_locked(user: &str, locked: bool) -> Result<(), Error> {
    homectl(
        &[
            "update".to_owned(),
            user.to_owned(),
            "--offline".to_owned(),
            format!("--locked={}", if locked { "yes" } else { "no" }),
        ],
        &[],
    )
}

/// Sets `user`'s groups to `groups`, through homed's copy of the record.
///
/// # Errors
/// When homectl cannot be run, refuses or takes too long.
pub fn set_groups(user: &str, groups: &[String]) -> Result<(), Error> {
    homectl(
        &[
            "update".to_owned(),
            user.to_owned(),
            "--offline".to_owned(),
            format!("--member-of={}", groups.join(",")),
        ],
        &[],
    )
}
