//! Whom the kernel takes a helper for: `losos-portal become`.
//!
//! std cannot give a child its groups without unsafe code, and setting them
//! here would change the whole relay. So the helper starts as root, does
//! nothing but become the person, and starts itself again as them.

use std::io;
use std::os::unix::process::CommandExt;

use nix::unistd::{setgid, setgroups, setuid, Gid, Uid};

use super::as_person::this_program;
use crate::Person;

/// A person's uid, gid and every group they are in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    uid: Uid,
    gid: Gid,
    groups: Vec<Gid>,
}

impl Identity {
    pub(super) fn of(person: &Person) -> Identity {
        Identity {
            uid: Uid::from_raw(person.uid),
            gid: Gid::from_raw(person.gid),
            groups: person.groups().into_iter().map(Gid::from_raw).collect(),
        }
    }

    /// The words after `become` that [`Identity::from_args`] reads.
    pub(super) fn to_args(&self) -> [String; 3] {
        let groups: Vec<String> = self.groups.iter().map(Gid::to_string).collect();
        [self.uid.to_string(), self.gid.to_string(), groups.join(",")]
    }

    /// The identity in a uid, a gid and groups with commas between them, or
    /// `None` when any of it is not a number.
    #[must_use]
    pub fn from_args(uid: &str, gid: &str, groups: &str) -> Option<Identity> {
        let groups = groups.split(',').map(|gid| gid.parse().map(Gid::from_raw));
        Some(Identity {
            uid: Uid::from_raw(uid.parse().ok()?),
            gid: Gid::from_raw(gid.parse().ok()?),
            groups: groups.collect::<Result<_, _>>().ok()?,
        })
    }

    /// Becomes them for good and starts this program again with `args`.
    /// Only returns what went wrong, and then `args` were never looked at.
    #[must_use]
    pub fn carry_on(&self, args: &[&str]) -> io::Error {
        let mut program = this_program();
        // The uid comes last: without root's, the others cannot be set.
        let changed = setgroups(&self.groups)
            .and_then(|()| setgid(self.gid))
            .and_then(|()| setuid(self.uid));
        match changed {
            Ok(()) => program.args(args).exec(),
            Err(e) => e.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_comes_back_from_its_words() {
        let identity = Identity {
            uid: Uid::from_raw(1000),
            gid: Gid::from_raw(100),
            groups: vec![Gid::from_raw(100), Gid::from_raw(27)],
        };
        assert_eq!(identity.to_args(), ["1000", "100", "100,27"]);
        assert_eq!(Identity::from_args("1000", "100", "100,27"), Some(identity));
    }

    #[test]
    fn half_an_identity_is_none() {
        for [uid, gid, groups] in [
            ["", "100", "100"],
            ["1000", "users", "100"],
            ["1000", "100", ""],
            ["1000", "100", "100,"],
            ["-1", "100", "100"],
        ] {
            assert_eq!(Identity::from_args(uid, gid, groups), None);
        }
    }
}
