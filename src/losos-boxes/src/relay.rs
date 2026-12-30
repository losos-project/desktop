//! `losos-boxes relay`, on the host: what the LosOS boxes machine reaches
//! of it, and the names it gives its boxes.

use std::collections::BTreeSet;
use std::fs::Permissions;
use std::io::{self, BufRead, BufReader};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::Path;

use losos_boxes::{hosts_file, LososBox, HOSTS_DIR, NAMES_PORT, RELAY_PORT, RESOLVE_SOCKET};
use losos_machines::Machine;
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{debug, info, warn};

use super::boxes_machine::{machine_address, machine_at};
use super::entries::remove;
use super::{keyring, paired};

/// Lets the LosOS boxes machine browse and resolve through this host's
/// resolved, which does mDNS on every network the host is on, the LAN
/// included: a machine behind the host's NAT can multicast only to the other
/// machines. Each vsock connection is let through to resolved's Varlink
/// socket if libvirt says the machine at its address was made from the
/// LosOS boxes template, and refused otherwise; the address is the one the
/// kernel stamps on the connection, so a machine cannot claim another's.
/// What goes through is resolved's lookup API: names, addresses, services,
/// records and browsing, nothing that changes the host.
///
/// On a second port it takes the names of the boxes that machine found, and
/// writes them into a hosts file for the machines' dnsmasq at that machine's
/// address, so the other machines' connections to a box go to it. The file
/// goes when the machine hangs up: a stopped machine routes nothing.
///
/// On a third it hands the machine its keyring's password (keyring.rs), and
/// on a fourth it remembers whether the machine has away boxes (paired.rs).
pub(super) fn relay() -> Result<()> {
    let listen = |port: u32| {
        vsock::VsockListener::bind(&vsock::VsockAddr::new(vsock::VMADDR_CID_ANY, port))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot listen on vsock port {port}"))
    };
    let (lookups, names, keyrings, pairings) = (
        listen(RELAY_PORT)?,
        listen(NAMES_PORT)?,
        listen(keyring::KEYRING_PORT)?,
        listen(paired::PAIRED_PORT)?,
    );
    info!(
        lookups = RELAY_PORT,
        names = NAMES_PORT,
        keyrings = keyring::KEYRING_PORT,
        pairings = paired::PAIRED_PORT,
        "relaying resolved to the LosOS boxes machine"
    );
    std::thread::scope(|scope| {
        for (listener, serve) in [
            (&lookups, relay_one as fn(vsock::VsockStream) -> Result<()>),
            (&names, name_boxes),
            (&keyrings, keyring::serve),
            (&pairings, paired::serve),
        ] {
            scope.spawn(move || {
                std::thread::scope(|connections| {
                    for stream in listener.incoming() {
                        match stream {
                            Ok(stream) => {
                                connections.spawn(move || {
                                    if let Err(e) = serve(stream) {
                                        warn!("{e:?}");
                                    }
                                });
                            }
                            Err(e) => warn!(error = %e, "cannot accept"),
                        }
                    }
                });
            });
        }
    });
    Ok(())
}

/// Keeps the hosts file of the LosOS boxes machine on `stream` in step with
/// the names it sends: one per line, each list ended by an empty line.
fn name_boxes(stream: vsock::VsockStream) -> Result<()> {
    let cid = stream.peer_addr().into_diagnostic()?.cid();
    let Some(Machine { name, .. }) = machine_at(cid)? else {
        info!(cid, "refused: not a LosOS boxes machine");
        return Ok(());
    };
    let address = machine_address(&name)?;
    let file = Path::new(HOSTS_DIR).join(&name);
    info!(%name, %address, "naming its boxes");
    let mut list = BTreeSet::new();
    let result = (|| -> Result<()> {
        for line in BufReader::new(stream).lines() {
            let line = line.into_diagnostic()?;
            if !line.is_empty() {
                // Only a name a box could have reaches dnsmasq: this machine
                // may not name anything else for the others to resolve.
                if let Some(found) = LososBox::found(&line, 80, None) {
                    list.insert(found.host);
                }
                continue;
            }
            // Beside the directory, not in it: dnsmasq reads every file there.
            let partial = Path::new(HOSTS_DIR).with_file_name(format!(".{name}.partial"));
            std::fs::write(
                &partial,
                hosts_file(address, list.iter().map(String::as_str)),
            )
            // dnsmasq reads it as a user of its own, and the relay's umask,
            // there for the keyring passwords, keeps every other user out.
            .and_then(|()| std::fs::set_permissions(&partial, Permissions::from_mode(0o644)))
            .and_then(|()| std::fs::rename(&partial, &file))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot write {}", file.display()))?;
            info!(%name, boxes = ?list, "named");
            list.clear();
        }
        Ok(())
    })();
    info!(%name, "stopped naming its boxes");
    remove(&file)?;
    result
}

fn relay_one(machine: vsock::VsockStream) -> Result<()> {
    let cid = machine.peer_addr().into_diagnostic()?.cid();
    let Some(Machine { name, .. }) = machine_at(cid)? else {
        info!(cid, "refused: not a LosOS boxes machine");
        return Ok(());
    };
    debug!(%name, cid, "relaying");
    let socket = UnixStream::connect(RESOLVE_SOCKET)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot reach systemd-resolved at {RESOLVE_SOCKET}"))?;
    let (mut from_machine, mut to_machine) = (machine.try_clone().into_diagnostic()?, machine);
    let (mut from_resolved, mut to_resolved) = (socket.try_clone().into_diagnostic()?, socket);
    // Either side hanging up ends both: a browse lasts until the machine
    // closes it, and resolved ends one when it restarts.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = io::copy(&mut from_machine, &mut to_resolved);
            let _ = to_resolved.shutdown(Shutdown::Both);
            let _ = from_machine.shutdown(Shutdown::Both);
        });
        let _ = io::copy(&mut from_resolved, &mut to_machine);
        let _ = to_machine.shutdown(Shutdown::Both);
        let _ = from_resolved.shutdown(Shutdown::Both);
    });
    Ok(())
}
