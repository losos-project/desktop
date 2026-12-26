//! Whose a bridge's socket is.

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use serde::Deserialize;

use super::Account;

/// Whose program a bridge is for, besides root's.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum User {
    /// Root's alone.
    #[default]
    Root,
    /// A service's own account, by name.
    Service(String),
    /// Whoever is in front of the computer, as their PipeWire is what plays.
    Person,
}

impl User {
    /// The first uid of a person's account; those below are the system's.
    const FIRST_PERSON: u32 = 1000;

    /// Sets who can connect to the socket at `path`.
    ///
    /// # Errors
    /// When there is no account of that name, or the socket cannot be changed.
    pub fn hold(&self, path: &Path) -> io::Result<()> {
        let mode = match self {
            User::Root => 0o600,
            User::Service(name) => {
                std::os::unix::fs::chown(path, Some(Account::named(name)?.uid), None)?;
                0o600
            }
            // People come and go while the socket is there, so each
            // connection is looked at instead ([`Self::admits`]).
            User::Person => 0o666,
        };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }

    /// Whether the socket is for account `peer`, with `front` in front.
    #[must_use]
    pub fn admits(&self, peer: u32, front: Option<u32>) -> bool {
        match self {
            User::Root | User::Service(_) => true,
            User::Person => peer == 0 || (peer >= Self::FIRST_PERSON && front == Some(peer)),
        }
    }

    /// The account whose session is on the screen, from logind. Others may be
    /// signed in behind it or keep programs running, and a microphone is not
    /// theirs meanwhile.
    #[must_use]
    pub fn front() -> Option<u32> {
        Self::active(&fs::read_to_string("/run/systemd/seats/seat0").ok()?)
    }

    fn active(seat: &str) -> Option<u32> {
        seat.lines()
            .find_map(|line| line.strip_prefix("ACTIVE_UID="))
            .and_then(|uid| uid.parse().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whoever_is_in_front_gets_through() {
        let admits = |peer, front| User::Person.admits(peer, front);
        assert!(admits(1000, Some(1000)));
        // Signed in too, but behind.
        assert!(!admits(1001, Some(1000)));
        assert!(!admits(1000, None));
        assert!(admits(0, None));
        // The login screen has no business here.
        assert!(!admits(995, Some(995)));
    }

    #[test]
    fn logind_says_who_is_in_front() {
        let seat = "# This is private data. Do not parse.\nIS_SEAT0=1\nCAN_MULTI_SESSION=1\n\
                    ACTIVE=c2\nACTIVE_UID=60514\nSESSIONS=c2 3\nUIDS=60514 1000\n";
        assert_eq!(User::active(seat), Some(60514));
        assert_eq!(User::active("IS_SEAT0=1\nCAN_MULTI_SESSION=1\n"), None);
    }
}
