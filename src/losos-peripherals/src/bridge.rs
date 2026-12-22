//! Sockets on the host for the ports of disposable machines: a sound card's
//! sound server, a printer's CUPS, a camera's video. Each is for one program of
//! the host's: a microphone or a camera is not every account's to use.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tracing::{info, warn};

use crate::host::connect_when_up;
use crate::splice::splice;
use crate::vsock;

/// A socket on the host for a port of the machine's, one for each machine
/// made: `<dir>/<machine>`, which appears once the machine answers on the
/// port and goes when the machine does.
#[derive(Clone, Debug, Deserialize)]
pub struct Bridge {
    pub dir: PathBuf,
    pub port: u32,
    #[serde(default)]
    pub user: User,
}

/// Whose program a bridge is for, besides root's.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum User {
    /// Root's alone.
    #[default]
    Root,
    /// A service's own account, by name.
    Service(String),
    /// Whoever is signed in, as their PipeWire is what plays.
    Person,
}

impl User {
    /// The first uid of a person's account; those below are the system's.
    const FIRST_PERSON: u32 = 1000;

    /// Sets who can connect to the socket at `path`.
    fn hold(&self, path: &Path) -> io::Result<()> {
        let mode = match self {
            User::Root => 0o600,
            User::Service(name) => {
                std::os::unix::fs::chown(path, Some(Self::uid(name)?), None)?;
                0o600
            }
            // People come and go while the socket is there, so each
            // connection is looked at instead ([`Self::admits`]).
            User::Person => 0o666,
        };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }

    /// Whether `conn` is from someone the socket is for.
    fn admits(&self, conn: &UnixStream) -> io::Result<bool> {
        let peer = Self::peer(conn)?;
        Ok(match self {
            User::Root | User::Service(_) => true,
            User::Person => peer == 0 || Self::signed_in(Path::new("/run/user"), peer),
        })
    }

    /// Whether `uid` is a person's and signed in: logind keeps a folder of
    /// theirs under `runtime` for as long as they are.
    fn signed_in(runtime: &Path, uid: u32) -> bool {
        uid >= Self::FIRST_PERSON
            && fs::symlink_metadata(runtime.join(uid.to_string()))
                .is_ok_and(|dir| dir.is_dir() && dir.uid() == uid)
    }

    fn uid(name: &str) -> io::Result<u32> {
        let wanted = CString::new(name)?;
        // SAFETY: `wanted` ends in a NUL; the answer is read before anything
        // else asks for an account.
        let found = unsafe { libc::getpwnam(wanted.as_ptr()).as_ref().map(|p| p.pw_uid) };
        found.ok_or_else(|| io::Error::other(format!("no account {name}")))
    }

    fn peer(conn: &UnixStream) -> io::Result<u32> {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: cred and len are valid for writes of the sizes given.
        let failed = unsafe {
            libc::getsockopt(
                conn.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut cred).cast(),
                &mut len,
            )
        };
        if failed != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(cred.uid)
    }
}

/// One bridge's socket for one machine.
pub struct Bridged {
    path: PathBuf,
    /// Set as the machine goes, under the lock the socket is made under,
    /// so the socket is either never made or is there to be removed.
    closed: Arc<Mutex<bool>>,
}

impl Bridged {
    /// `bridge`'s socket for machine `cid`, called `name`.
    pub fn open(bridge: &Bridge, cid: u32, name: &str) -> Bridged {
        let bridged = Bridged {
            path: bridge.dir.join(name),
            closed: Arc::new(Mutex::new(false)),
        };
        let (bridge, path, closed) = (bridge.clone(), bridged.path.clone(), bridged.closed.clone());
        thread::spawn(move || bridge.serve(cid, &path, &closed));
        bridged
    }
}

impl Drop for Bridged {
    fn drop(&mut self) {
        *self.closed.lock().expect("not poisoned") = true;
        // Wakes the listener, which sees it is closed and stops.
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}

impl Bridge {
    /// Makes `path` once machine `cid` answers on the port, a NixOS machine
    /// taking a while to boot, so whatever watches for the socket finds one
    /// it can use; then joins every connection to it to a connection to the
    /// port, until the machine goes.
    fn serve(&self, cid: u32, path: &Path, closed: &Mutex<bool>) {
        let port = self.port;
        if let Err(e) = connect_when_up(cid, port, Duration::from_secs(300)) {
            return warn!(cid, port, error = %e, "the machine never answered; no socket for it");
        }
        let listener = {
            let closed = closed.lock().expect("not poisoned");
            if *closed {
                return;
            }
            match self.listen(path) {
                Ok(listener) => listener,
                Err(e) => {
                    warn!(path = %path.display(), error = %e, "cannot make a bridge's socket");
                    return;
                }
            }
        };
        info!(path = %path.display(), cid, port, "bridged");
        for conn in listener.incoming() {
            if *closed.lock().expect("not poisoned") {
                return;
            }
            let Ok(conn) = conn else { continue };
            if !self.user.admits(&conn).unwrap_or(false) {
                warn!(path = %path.display(), "refused: not who the socket is for");
                continue;
            }
            thread::spawn(move || Self::join(&conn, cid, port));
        }
    }

    /// The socket at `path`. Until it is given away only root can connect:
    /// bound, it is nobody else's to write to.
    fn listen(&self, path: &Path) -> io::Result<UnixListener> {
        let _ = fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        self.user.hold(path)?;
        Ok(listener)
    }

    fn join(conn: &UnixStream, cid: u32, port: u32) {
        match vsock::connect(cid, port) {
            Ok(to) => splice(conn, &to),
            Err(e) => warn!(cid, port, error = %e, "cannot reach the machine"),
        }
    }
}

#[cfg(test)]
mod tests;
