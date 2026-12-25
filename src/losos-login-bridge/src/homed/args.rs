//! The `homectl` arguments that make a company account, or bring one in line.

use super::{Record, ADMIN_GROUP};
use crate::{join::Joined, login::Person};

/// The groups derisk's Setup puts the first account in when the system has
/// them (derisk-install's `DEVICE_GROUPS`): a company account gets the same
/// at creation, so its Wi-Fi works as anyone else's does.
pub const DEVICE_GROUPS: &[&str] = &["networkmanager"];

/// The groups a person's record should have: what it has, `wheel` as the
/// administrator groups say.
#[must_use]
pub fn groups(current: &[String], admin: bool) -> Vec<String> {
    let mut groups: Vec<String> = current
        .iter()
        .filter(|g| *g != ADMIN_GROUP)
        .cloned()
        .collect();
    if admin {
        groups.insert(0, ADMIN_GROUP.to_owned());
    }
    groups
}

/// The `homectl create` arguments for a new company account.
#[must_use]
pub fn create_args(person: &Person, joined: &Joined, device_groups: &[String]) -> Vec<String> {
    let groups = groups(device_groups, joined.is_admin(&person.groups));
    let mut args = vec![
        "create".to_owned(),
        person.name.clone(),
        format!("--realm={}", joined.realm),
        format!("--real-name={}", person.display_name),
        // The password is LosOS Login's, whose rules the box sets; this
        // computer's libpwquality must not refuse a password the company
        // accepted.
        "--enforce-password-policy=no".to_owned(),
    ];
    if !groups.is_empty() {
        args.push(format!("--member-of={}", groups.join(",")));
    }
    if let Some(email) = &person.email {
        args.push(format!("--email-address={email}"));
    }
    args
}

/// The `homectl update --offline` arguments that bring `record` in line
/// with `person`, or none when it already is.
#[must_use]
pub fn update_args(record: &Record, person: &Person, joined: &Joined) -> Vec<String> {
    let mut args = Vec::new();
    if record.real_name.as_deref() != Some(person.display_name.as_str()) {
        args.push(format!("--real-name={}", person.display_name));
    }
    if let Some(email) = &person.email {
        if record.email.as_deref() != Some(email.as_str()) {
            args.push(format!("--email-address={email}"));
        }
    }
    let wanted = groups(&record.member_of, joined.is_admin(&person.groups));
    let mut have = record.member_of.clone();
    let mut want = wanted.clone();
    have.sort();
    want.sort();
    if have != want {
        // --member-of replaces the list, so it carries every group kept.
        args.push(format!("--member-of={}", wanted.join(",")));
    }
    // LosOS Login just accepted them, so a lock the bridge's sync set when
    // they were gone from it no longer holds.
    if record.locked {
        args.push("--locked=no".to_owned());
    }
    if args.is_empty() {
        return args;
    }
    let mut full = vec![
        "update".to_owned(),
        person.name.clone(),
        "--offline".to_owned(),
    ];
    full.extend(args);
    full
}

/// [`DEVICE_GROUPS`] that `/etc/group` lists: homectl refuses an account
/// in a group that does not exist.
#[must_use]
pub fn device_groups(group_file: &str) -> Vec<String> {
    DEVICE_GROUPS
        .iter()
        .filter(|name| {
            group_file
                .lines()
                .any(|l| l.split(':').next() == Some(**name))
        })
        .map(|s| (*s).to_owned())
        .collect()
}
