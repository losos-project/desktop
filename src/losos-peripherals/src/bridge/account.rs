//! An account of the host's, looked up by its name or by what it connects with.

use std::ffi::CString;
use std::io;
use std::os::fd::AsRawFd as _;
use std::os::unix::net::UnixStream;

use crate::sockaddr::length_of;

/// An account of the host's.
pub struct Account {
    pub uid: u32,
}

impl Account {
    /// The account called `name`.
    pub(super) fn named(name: &str) -> io::Result<Self> {
        let wanted = CString::new(name)?;
        // SAFETY: `wanted` ends in a NUL; the answer is read before anything
        // else asks for an account.
        let found = unsafe { libc::getpwnam(wanted.as_ptr()).as_ref().map(|p| p.pw_uid) };
        found
            .map(|uid| Self { uid })
            .ok_or_else(|| io::Error::other(format!("no account {name}")))
    }

    /// The account at the other end of `conn`.
    ///
    /// # Errors
    /// When the kernel does not say whose it is.
    pub fn peer(conn: &UnixStream) -> io::Result<Self> {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = length_of::<libc::ucred>()?;
        // SAFETY: cred and len are valid for writes of the sizes given.
        let failed = unsafe {
            libc::getsockopt(
                conn.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut cred).cast(),
                &raw mut len,
            )
        };
        if failed != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { uid: cred.uid })
    }
}
