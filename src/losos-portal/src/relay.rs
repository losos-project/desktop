//! `losos-portal relay`, on the host as root: the one way to the portal
//! machine, for the host's apps over a socket and for every machine's over
//! vsock.
//!
//! It knows who asks from the connection itself: a machine by the vsock
//! address libvirt gave it, the host's apps by their uid, which must be the
//! person whose session is in front. A machine that belongs to one person,
//! as pm's per-person machines do (`<pm:person>` in its libvirt metadata),
//! is heard only while that person is in front. It starts the portal machine for that
//! person when it is not running, with their home and their drives shared
//! into it, and stops it once nothing has asked for a while. And it keeps
//! the only record of which files each person picked for which machine
//! ([`Grants`]):
//! a machine may fetch those and write them back, and nothing else. A
//! folder picked for it counts with everything under it, so a machine may
//! write, add and remove files there, never above it.

mod as_person;
mod call;
mod caller;
mod identity;
mod portal;
mod request;

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use losos_machines::Machines;
use miette::{Context, IntoDiagnostic, Result};
use tracing::{debug, info, warn};
use vsock::{VsockListener, VMADDR_CID_ANY};

pub(crate) use as_person::as_person;
pub use caller::active_person;
pub use identity::Identity;

use self::caller::{peer_uid, Bound, Caller};
use crate::grants::Grants;
use crate::slots::{Shares, Slots};
use crate::{PORTAL_CID, RELAY_PORT, RELAY_SOCKET};

/// Where the relay keeps what it must not forget across a restart: the
/// files each machine was given.
const GRANTS: &str = "/run/losos-portal/grants.json";

pub struct Config {
    /// The portal machine's name, whose unit is
    /// `losos-service-machine-<name>.service`.
    pub machine: String,
    /// How long it runs with nothing asked of it before it is stopped.
    pub idle: Duration,
    /// How long it may take to boot, from being started to answering.
    pub boot: Duration,
}

struct Relay {
    config: Config,
    grants: Grants,
    /// Requests the portal machine is answering now; it is never stopped
    /// under one.
    busy: AtomicUsize,
    last: Mutex<Instant>,
    /// One start at a time.
    starting: Mutex<()>,
}

/// Relays requests for as long as the program runs.
///
/// # Errors
/// If the relay's socket or its vsock port cannot be listened on.
pub fn run(config: Config) -> Result<()> {
    let relay = Relay {
        config,
        grants: Grants::open(Path::new(GRANTS)),
        busy: AtomicUsize::new(0),
        last: Mutex::new(Instant::now()),
        starting: Mutex::new(()),
    };

    let _ = std::fs::remove_file(RELAY_SOCKET);
    let local = UnixListener::bind(RELAY_SOCKET)
        .into_diagnostic()
        .wrap_err_with(|| format!("listening on {RELAY_SOCKET}"))?;
    // Any account may connect; who it is decides what it gets.
    std::fs::set_permissions(RELAY_SOCKET, std::fs::Permissions::from_mode(0o666))
        .into_diagnostic()?;
    let machines = VsockListener::bind_with_cid_port(VMADDR_CID_ANY, RELAY_PORT)
        .into_diagnostic()
        .wrap_err_with(|| format!("listening on vsock port {RELAY_PORT}"))?;
    info!(
        port = RELAY_PORT,
        socket = RELAY_SOCKET,
        "relaying portal requests"
    );

    // Connections being served: a peer that opens them without end gets no
    // more threads than this, and a machine only a small part of them. The
    // host's own dialogs have places no machine can take.
    let own = Slots::new(64);
    let slots = Slots::new(128);
    let shares = Shares::new(16);
    thread::scope(|scope| {
        let (relay, own, slots) = (&relay, &own, &slots);
        scope.spawn(move || relay.idle());
        scope.spawn(move || {
            for stream in local.incoming() {
                let Ok(stream) = stream else { continue };
                let Some(slot) = own.take() else {
                    warn!("refused: too many connections");
                    continue;
                };
                scope.spawn(move || {
                    let _slot = slot;
                    let caller = match peer_uid(&stream) {
                        Ok(uid) if active_person().is_some_and(|p| p.uid == uid) => Caller::Host,
                        Ok(uid) => {
                            warn!(uid, "refused: not the person in front");
                            return;
                        }
                        Err(e) => {
                            warn!(error = %e, "refused: no peer credentials");
                            return;
                        }
                    };
                    let Ok(uid) = peer_uid(&stream) else { return };
                    if let Err(e) = relay.one(&caller, &Bound::Uid(uid), stream) {
                        debug!(error = %e, "host request");
                    }
                });
            }
        });
        for stream in machines.incoming() {
            let Ok(stream) = stream else { continue };
            let cid = match stream.peer_addr() {
                Ok(peer) => peer.cid(),
                Err(e) => {
                    warn!(error = %e, "refused: no peer address");
                    continue;
                }
            };
            let (Some(share), Some(slot)) = (shares.take(cid), slots.take()) else {
                warn!(cid, "refused: too many connections");
                continue;
            };
            scope.spawn(move || {
                let _slots = (share, slot);
                let mut bound = Bound::Anyone;
                let caller = match cid {
                    PORTAL_CID => Caller::Portal,
                    cid => match Machines::look().and_then(|machines| machines.at(cid)) {
                        Ok(Some(found)) if found.name != relay.config.machine => {
                            if let Some(owner) = &found.person {
                                if active_person().is_none_or(|p| &p.name != owner) {
                                    warn!(machine = %found.name, %owner, "refused: its person is not in front");
                                    return;
                                }
                                bound = Bound::Owner(owner.clone());
                            }
                            Caller::Machine(found)
                        }
                        Ok(_) => {
                            warn!(cid, "refused: no machine has this address");
                            return;
                        }
                        Err(e) => {
                            warn!(cid, error = %e, "refused: cannot tell which machine asks");
                            return;
                        }
                    },
                };
                if let Err(e) = relay.one(&caller, &bound, stream) {
                    debug!(error = %e, "machine request");
                }
            });
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests;
