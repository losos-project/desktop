//! An account of the host's, looked up by its name or by what it connects with.

use std::io;
use std::os::unix::net::UnixStream;

use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};

/// An account of the host's.
pub struct Account {
    pub uid: u32,
}

impl Account {
    /// The account called `name`.
    pub(super) fn named(name: &str) -> io::Result<Self> {
        let found = nix::unistd::User::from_name(name).ok().flatten();
        found
            .map(|user| Self {
                uid: user.uid.as_raw(),
            })
            .ok_or_else(|| io::Error::other(format!("no account {name}")))
    }

    /// The account at the other end of `conn`.
    ///
    /// # Errors
    /// When the kernel does not say whose it is.
    pub fn peer(conn: &UnixStream) -> io::Result<Self> {
        let uid = getsockopt(conn, PeerCredentials)?.uid();
        Ok(Self { uid })
    }
}
