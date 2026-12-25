//! Who is being answered at the control socket (host/bluetoothctl.rs).
//! Anyone may connect to it, so nobody may have more of the router than a
//! program that asks a question needs.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::bridge::Account;
use crate::guest::Request;

/// What a caller gets.
#[derive(Clone, Copy)]
enum Limit {
    /// Connections at once, everybody's.
    Connections = 64,
    /// Those of one account, so that one leaves room for the others.
    Account = 16,
    /// Bytes in a request.
    Request = 64 * 1024,
    /// Seconds without a byte of it, or of the answer taken.
    Silence = 10,
}

/// The connections being answered, by account.
#[derive(Clone, Default)]
pub struct Callers(Arc<Mutex<HashMap<u32, usize>>>);

/// One of them, which counts until it is dropped.
pub struct Caller {
    pub conn: UnixStream,
    uid: u32,
    callers: Callers,
}

impl Callers {
    fn held(&self) -> MutexGuard<'_, HashMap<u32, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `conn`, if there is room for one more of its account's.
    ///
    /// # Errors
    /// When there is no room, or nobody can say whose it is.
    pub fn admit(&self, conn: UnixStream) -> io::Result<Caller> {
        let uid = Account::peer(&conn)?.uid;
        let silence = Some(Duration::from_secs(Limit::Silence as u64));
        conn.set_read_timeout(silence)?;
        conn.set_write_timeout(silence)?;
        let mut held = self.held();
        let all: usize = held.values().sum();
        let own = held.get(&uid).copied().unwrap_or_default();
        if all >= Limit::Connections as usize || own >= Limit::Account as usize {
            return Err(io::Error::other(format!("too many connections, uid {uid}")));
        }
        held.insert(uid, own + 1);
        Ok(Caller {
            conn,
            uid,
            callers: self.clone(),
        })
    }
}

impl Caller {
    /// What it asks: one line.
    ///
    /// # Errors
    /// When no whole request comes in time.
    pub fn request(&self) -> io::Result<Request> {
        let mut line = String::new();
        BufReader::new((&self.conn).take(Limit::Request as u64)).read_line(&mut line)?;
        serde_json::from_str(&line).map_err(io::Error::other)
    }
}

impl Drop for Caller {
    fn drop(&mut self) {
        let mut held = self.callers.held();
        if let Some(own) = held.get_mut(&self.uid) {
            *own -= 1;
            if *own == 0 {
                held.remove(&self.uid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn one_account_leaves_room_for_the_others() {
        let callers = Callers::default();
        let admit = || callers.admit(UnixStream::pair().unwrap().0);
        let mut held: Vec<Caller> = (0..16).map(|_| admit().unwrap()).collect();
        assert!(admit().is_err());
        held.pop();
        held.push(admit().unwrap());
        assert!(admit().is_err());
        drop(held);
        assert!(callers.held().is_empty());
    }

    #[test]
    fn a_request_ends() {
        let callers = Callers::default();
        let (near, far) = UnixStream::pair().unwrap();
        let caller = callers.admit(far).unwrap();
        (&near).write_all(b"{\"args\": [\"show\"]}\n").unwrap();
        assert_eq!(caller.request().unwrap().args, ["show"]);

        // One without an end is cut off, though more of it is there.
        let endless = vec![b'['; 1024 * 1024];
        let writer = std::thread::spawn(move || (&near).write_all(&endless));
        assert!(caller.request().is_err());
        drop(caller);
        assert!(writer.join().unwrap().is_err());

        // And so is one that never comes.
        let (_near, far) = UnixStream::pair().unwrap();
        let caller = callers.admit(far).unwrap();
        assert!(caller.conn.read_timeout().unwrap().is_some());
        let soon = Some(Duration::from_millis(10));
        caller.conn.set_read_timeout(soon).unwrap();
        assert!(caller.request().is_err());
    }
}
