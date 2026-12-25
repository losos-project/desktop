//! The DNS forwarder resolved sends every query to.
//!
//! resolved stays the system's resolver, with its cache, its stub on
//! 127.0.0.53, mDNS and LLMNR. The OS gives NetworkManager a dummy link whose
//! only DNS server is this forwarder, for every domain and ahead of every
//! other link (nixos/modules/adblock.nix), so every query for the wider
//! internet comes here and the networks' own servers are handed to resolved
//! for nothing. A blocked name is answered on the spot; anything else goes,
//! unchanged, to the servers the network handed out, which NetworkManager
//! still lists for each device and `nmcli` reads back.
//!
//! Queries go through a bounded queue to a few worker threads: resolved
//! caches and coalesces, so what reaches here is a desktop's worth of
//! cache misses, and a worker blocked on a slow upstream holds up only its
//! own query. When every worker is busy and the queue is full, a query is
//! dropped and the client retries, as DNS clients do. Every thread is
//! scoped to `run`, which shares its state by reference.
//!
//! With encrypted DNS on, the networks' servers are asked only about names
//! that exist on the local network alone (`LOCAL_ZONES`); everything else
//! goes over HTTPS or TLS to the servers chosen for it (encrypted.rs), and
//! when none of them answers the query fails. Falling back to the
//! network's server would hand anyone who can block ports 443 and 853 every
//! name in plain text. The one exception is a captive portal, unless
//! encrypted DNS is strict (portal.rs).

mod answer;
mod forward;
mod local;
mod mode;
mod sockets;
mod state;
mod switch;

use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::{Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::TrySendError;
use tracing::{debug, info};

use crate::lists::Paths;
use crate::upstreams::load_upstreams;
use answer::answer;
use forward::read_tcp_message;
use state::{load_list, modified, refresh_upstreams, Shared, State};

pub use mode::Mode;
pub use sockets::Sockets;
pub use switch::Switch;

/// How often the compiled list is checked for changes and the upstreams
/// read again.
const RELOAD_EVERY: Duration = Duration::from_secs(15);

/// Worker threads answering UDP queries, and how many queries may wait
/// for one: enough for a burst of cache misses, few enough that a dead
/// upstream cannot pile up minutes of work.
const WORKERS: usize = 8;
const QUEUE: usize = 256;
/// How often the encrypted DNS switch is looked at, so turning it on takes
/// effect within a second rather than a reload's fifteen.
const SWITCH_EVERY: Duration = Duration::from_secs(1);

fn serve_tcp_client(shared: &Shared, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    // A client may send several queries on one connection.
    loop {
        let query = match read_tcp_message(&mut stream) {
            Ok(q) => q,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        };
        if let Some(reply) = answer(shared, &query, true) {
            stream.write_all(&(reply.len() as u16).to_be_bytes())?;
            stream.write_all(&reply)?;
        }
    }
}

/// Serves until the process is stopped; nothing it meets ends it, so it
/// has nothing to return.
pub fn run(sockets: Sockets, paths: &Paths) {
    let own = sockets.local_addrs();
    let list = paths.dns();
    let switch = Switch::new(paths);
    let encrypted = switch.read();
    info!(on = encrypted.is_some(), "encrypted DNS");
    let shared = Shared {
        state: RwLock::new(State {
            blocklist: load_list(&list),
            upstreams: load_upstreams(&own),
            encrypted,
        }),
        list,
        switch,
        own,
        refreshed: Mutex::new(Instant::now()),
        portal_until: Mutex::new(None),
        portal_checked: Mutex::new(None),
    };
    let shared = &shared;

    // One UDP query per message: the datagram and who sent it, with the
    // socket it came on to answer from.
    let (queue, queries) = crossbeam_channel::bounded::<(Vec<u8>, SocketAddr, &UdpSocket)>(QUEUE);

    thread::scope(|s| {
        // The encrypted DNS settings, by modification time, and whether
        // the person's switch is there at all.
        s.spawn(move || {
            let mut seen = shared.switch.stamp();
            loop {
                thread::sleep(SWITCH_EVERY);
                let now = shared.switch.stamp();
                if now == seen {
                    continue;
                }
                seen = now;
                let encrypted = shared.switch.read();
                info!(on = encrypted.is_some(), "encrypted DNS");
                if let Ok(mut state) = shared.state.write() {
                    state.encrypted = encrypted;
                }
            }
        });

        // Reloads: the blocklist after an update, checked by modification
        // time so an update needs no signal to reach a running forwarder,
        // and the upstreams, which a network change moves without touching
        // any file this could watch.
        s.spawn(move || {
            let mut list_time = modified(&shared.list);
            loop {
                thread::sleep(RELOAD_EVERY);
                let now = modified(&shared.list);
                if now != list_time {
                    list_time = now;
                    let list = load_list(&shared.list);
                    if let Ok(mut state) = shared.state.write() {
                        state.blocklist = list;
                    }
                }
                refresh_upstreams(shared, Duration::ZERO);
            }
        });

        for _ in 0..WORKERS {
            let queries = queries.clone();
            s.spawn(move || {
                for (query, from, socket) in queries {
                    let started = Instant::now();
                    if let Some(reply) = answer(shared, &query, false) {
                        let _ = socket.send_to(&reply, from);
                    }
                    debug!(elapsed = ?started.elapsed(), "answered");
                }
            });
        }

        // A TCP client gets a thread of its own for as long as it stays
        // connected; there are few, and each may send several queries.
        for listener in &sockets.tcp {
            s.spawn(move || {
                for stream in listener.incoming().flatten() {
                    s.spawn(move || {
                        if let Err(error) = serve_tcp_client(shared, stream) {
                            debug!(%error, "TCP client");
                        }
                    });
                }
            });
        }

        for socket in &sockets.udp {
            let queue = queue.clone();
            s.spawn(move || {
                let mut buf = vec![0u8; 65535];
                loop {
                    let Ok((n, from)) = socket.recv_from(&mut buf) else {
                        continue;
                    };
                    match queue.try_send((buf[..n].to_vec(), from, socket)) {
                        Ok(()) => {}
                        Err(TrySendError::Full(_)) => {
                            debug!(%from, "query dropped, every worker is busy")
                        }
                        Err(TrySendError::Disconnected(_)) => return,
                    }
                }
            });
        }
    });
}
