//! How many connections are taken at once.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

/// Connections held open, in all and from each address, so that one peer
/// opening sockets without end cannot use up the server's threads.
pub struct Slots {
    held: Mutex<HashMap<IpAddr, usize>>,
}

/// One connection's place; it is given back when this is dropped.
pub struct Slot {
    slots: Arc<Slots>,
    peer: IpAddr,
}

impl Slots {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            held: Mutex::new(HashMap::new()),
        })
    }

    /// A place for a connection from `peer`, or `None` when there are
    /// already too many, in all or from it.
    pub fn take(self: &Arc<Self>, peer: IpAddr) -> Option<Slot> {
        let mut held = self.held.lock().ok()?;
        let all: usize = held.values().sum();
        let mine = held.entry(peer).or_insert(0);
        if all >= 64 || *mine >= 16 {
            if *mine == 0 {
                held.remove(&peer);
            }
            return None;
        }
        *mine += 1;
        Some(Slot {
            slots: self.clone(),
            peer,
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let Ok(mut held) = self.slots.held.lock() else {
            return;
        };
        if let Some(mine) = held.get_mut(&self.peer) {
            *mine -= 1;
            if *mine == 0 {
                held.remove(&self.peer);
            }
        }
    }
}
