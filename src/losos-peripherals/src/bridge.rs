//! Sockets on the host for the ports of disposable machines: a sound card's
//! sound server, a printer's CUPS, a camera's video. Each is for one program of
//! the host's: a microphone or a camera is not every account's to use.

use std::fs;
use std::io;
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tracing::{info, warn};

use crate::host::connect_when_up;
use crate::splice::splice;
use crate::vsock;

pub use account::Account;
pub use user::User;

mod account;
mod user;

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

/// One bridge's socket for one machine.
pub struct Bridged {
    path: PathBuf,
    /// The socket is made under this lock, and as the machine goes `closed`
    /// is set under it, so the socket is either never made or is there to
    /// be removed.
    held: Arc<Mutex<Held>>,
}

/// What a bridge knows of its socket's users.
#[derive(Default)]
struct Held {
    closed: bool,
    /// The account in front, as last looked up.
    front: Option<u32>,
    joined: Vec<Weak<UnixStream>>,
}

impl Bridged {
    /// `bridge`'s socket for machine `cid`, called `name`.
    #[must_use]
    pub fn open(bridge: &Bridge, cid: u32, name: &str) -> Bridged {
        let bridged = Bridged {
            path: bridge.dir.join(name),
            held: Arc::default(),
        };
        let (bridge, path, held) = (bridge.clone(), bridged.path.clone(), bridged.held.clone());
        thread::spawn(move || bridge.serve(cid, &path, &held));
        bridged
    }
}

impl Drop for Bridged {
    fn drop(&mut self) {
        self.held.lock().expect("not poisoned").closed = true;
        // Wakes the listener, which sees it is closed and stops.
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}

impl Held {
    /// Takes `now` for the account in front. When that is another one, what
    /// the one before had joined ends.
    fn turn_to(&mut self, now: Option<u32>) -> bool {
        if self.front == now {
            return false;
        }
        self.front = now;
        for conn in self.joined.drain(..).filter_map(|conn| conn.upgrade()) {
            let _ = conn.shutdown(Shutdown::Both);
        }
        true
    }

    fn join(&mut self, conn: UnixStream) -> Arc<UnixStream> {
        let conn = Arc::new(conn);
        self.joined.retain(|conn| conn.strong_count() > 0);
        self.joined.push(Arc::downgrade(&conn));
        conn
    }
}

impl Bridge {
    /// Makes `path` once machine `cid` answers on the port, however long that
    /// takes, and joins its connections to the port until the machine goes.
    fn serve(&self, cid: u32, path: &Path, held: &Mutex<Held>) {
        while connect_when_up(cid, self.port, Duration::from_secs(5)).is_err() {
            if held.lock().expect("not poisoned").closed {
                return;
            }
        }
        thread::scope(|s| {
            if self.user == User::Person {
                held.lock().expect("not poisoned").front = User::front();
                s.spawn(|| Self::follow(path, held));
            }
            while self.listen_and_join(cid, path, held) {}
        });
    }

    /// Sees who is in front, until the machine goes. On a change the listener
    /// is woken to make the socket anew: that is how the PipeWire of whoever
    /// is in front now, which watches the folder, learns of its turn.
    fn follow(path: &Path, held: &Mutex<Held>) {
        loop {
            thread::sleep(Duration::from_secs(1));
            let mut held = held.lock().expect("not poisoned");
            if held.closed {
                return;
            }
            if held.turn_to(User::front()) {
                drop(held);
                let _ = UnixStream::connect(path);
            }
        }
    }

    /// Makes the socket and joins its connections; whether it is to be made
    /// again, for another account.
    fn listen_and_join(&self, cid: u32, path: &Path, held: &Mutex<Held>) -> bool {
        let port = self.port;
        let (listener, front) = {
            let mut held = held.lock().expect("not poisoned");
            if held.closed {
                return false;
            }
            match self.listen(path) {
                Ok(listener) => (listener, held.front),
                Err(e) => {
                    warn!(path = %path.display(), error = %e, "cannot make a bridge's socket");
                    held.closed = true;
                    return false;
                }
            }
        };
        info!(path = %path.display(), cid, port, "bridged");
        for conn in listener.incoming() {
            let mut held = held.lock().expect("not poisoned");
            if held.closed || held.front != front {
                return !held.closed;
            }
            let Ok(conn) = conn else { continue };
            if !Account::peer(&conn).is_ok_and(|peer| self.user.admits(peer.uid, front)) {
                warn!(path = %path.display(), "refused: not who the socket is for");
                continue;
            }
            let conn = held.join(conn);
            thread::spawn(move || Self::join(&conn, cid, port));
        }
        false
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
