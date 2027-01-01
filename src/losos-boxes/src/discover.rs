//! The boxes on the network: browsed for, resolved, and asked for a box's
//! state when they only say they are workstations.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, SocketAddrV6, TcpStream};
use std::time::{Duration, Instant};

use losos_boxes::{
    browse_events, is_box_state, ok_body, parse_resolved, resolve_parameters, state_request, Boxes,
    Change, Instance, LososBox, Seen, Unsure, BOX_TYPE, DOMAIN, WORKSTATION_TYPE,
};
use miette::{bail, Result};
use serde_json::json;
use tracing::{debug, warn};

use super::resolver::Varlink;

/// How long a workstation gets to answer for `/setup/state.json`, per
/// address. A box on the LAN answers in milliseconds.
pub(super) const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Browses `service_type` until resolved hangs up or the connection is shut
/// down, sending each instance it adds or removes. Returns why it stopped.
fn browse(
    mut varlink: Varlink,
    service_type: &str,
    seen: &crossbeam_channel::Sender<Seen>,
) -> Result<()> {
    varlink.send(
        "io.systemd.Resolve.BrowseServices",
        &json!({ "type": service_type, "domain": DOMAIN }),
        true,
    )?;
    while let Some(reply) = varlink.receive()? {
        for event in browse_events(&reply.parameters) {
            if seen.send(event).is_err() {
                return Ok(());
            }
        }
        if !reply.continues {
            break;
        }
    }
    bail!("systemd-resolved stopped browsing {service_type}");
}

/// What `instance` is, if it is a box: resolved for its host, and, for a
/// workstation, asked for a box's state.
fn identify(resolver: &mut Varlink, instance: &Instance) -> Result<Option<LososBox>> {
    let reply = resolver.call(
        "io.systemd.Resolve.ResolveService",
        &resolve_parameters(instance),
    )?;
    let Some(service) = parse_resolved(&reply) else {
        return Ok(None);
    };
    if instance.service_type == BOX_TYPE {
        return Ok(LososBox::announced(&service));
    }
    // A workstation: a box serves its state on its front port, 80, whatever
    // port the workstation record names.
    Ok(LososBox::found(&service.host, 80, None).filter(|b| probe(&b.host, &service.addresses)))
}

/// Whether the machine at `addresses` answers `/setup/state.json` as a box.
/// IPv4 first: a box's nginx listens there on every version so far.
fn probe(host: &str, addresses: &[(IpAddr, u32)]) -> bool {
    let mut ordered: Vec<&(IpAddr, u32)> = addresses.iter().collect();
    ordered.sort_by_key(|(ip, _)| ip.is_ipv6());
    ordered.into_iter().any(|&(ip, ifindex)| {
        let socket = match ip {
            IpAddr::V4(_) => SocketAddr::new(ip, 80),
            IpAddr::V6(v6) => {
                // A link-local address means nothing without its interface.
                let scope = if v6.segments()[0] & 0xffc0 == 0xfe80 {
                    ifindex
                } else {
                    0
                };
                SocketAddr::V6(SocketAddrV6::new(v6, 80, 0, scope))
            }
        };
        let answer = (|| -> io::Result<Vec<u8>> {
            let mut stream = TcpStream::connect_timeout(&socket, PROBE_TIMEOUT)?;
            stream.set_read_timeout(Some(PROBE_TIMEOUT))?;
            stream.set_write_timeout(Some(PROBE_TIMEOUT))?;
            stream.write_all(state_request(host).as_bytes())?;
            let mut response = Vec::new();
            stream.take(64 * 1024).read_to_end(&mut response)?;
            Ok(response)
        })();
        match answer {
            Ok(response) => ok_body(&response).is_some_and(is_box_state),
            Err(e) => {
                debug!(%host, %socket, error = %e, "no answer for /setup/state.json");
                false
            }
        }
    })
}

/// Browses both types and hands every change in the boxes present to
/// `apply`, until it fails, resolved stops browsing or `until` passes. Two threads
/// read the browsers; this one resolves and probes, one instance at a time,
/// so the order of a removal after its addition is kept.
pub(super) fn run(
    until: Option<Instant>,
    mut apply: impl FnMut(&Change) -> Result<()>,
) -> Result<Boxes> {
    let browsers = [BOX_TYPE, WORKSTATION_TYPE]
        .into_iter()
        .map(|t| Ok((t, Varlink::connect()?)))
        .collect::<Result<Vec<_>>>()?;
    let handles = browsers
        .iter()
        .map(|(_, v)| v.handle())
        .collect::<Result<Vec<_>>>()?;
    let mut resolver = Varlink::connect_to_call()?;
    let (mut boxes, mut unsure) = (Boxes::default(), Unsure::default());

    let (seen_tx, seen) = crossbeam_channel::bounded::<Seen>(64);
    let (done_tx, done) = crossbeam_channel::bounded::<Result<()>>(browsers.len());
    std::thread::scope(|scope| {
        for (service_type, varlink) in browsers {
            let (seen_tx, done_tx) = (seen_tx.clone(), done_tx.clone());
            scope.spawn(move || {
                let _ = done_tx.send(browse(varlink, service_type, &seen_tx));
            });
        }
        drop(seen_tx);

        let deadline = match until {
            Some(until) => crossbeam_channel::at(until),
            None => crossbeam_channel::never(),
        };
        let outcome = (|| -> Result<()> {
            loop {
                let again = unsure
                    .due()
                    .map_or_else(crossbeam_channel::never, crossbeam_channel::at);
                let event = crossbeam_channel::select! {
                    recv(again) -> _ => match unsure.next(Instant::now()) {
                        Some(instance) => Seen::Added(instance),
                        None => continue,
                    },
                    recv(seen) -> event => match event {
                        Ok(event) => event,
                        // Both browsers stopped; the first reason is the one to report.
                        Err(_) => return done.try_recv().unwrap_or(Ok(())),
                    },
                    // One browser stopping is the end of watching: a box
                    // could no longer leave the list, or join it.
                    recv(done) -> why => return why.unwrap_or(Ok(())),
                    recv(deadline) -> _ => return Ok(()),
                };
                let changes = match event {
                    Seen::Added(instance) => match identify(&mut resolver, &instance) {
                        Ok(Some(found)) => {
                            unsure.forget(&instance);
                            boxes.replace(instance, found)
                        }
                        Ok(None) => {
                            unsure.ask_again(instance, Instant::now());
                            Vec::new()
                        }
                        Err(e) => {
                            warn!(name = %instance.name, error = ?e, "cannot resolve");
                            unsure.ask_again(instance, Instant::now());
                            // What was asked may still be answered there.
                            resolver = Varlink::connect_to_call()?;
                            Vec::new()
                        }
                    },
                    Seen::Removed(instance) => {
                        unsure.forget(&instance);
                        boxes.remove(&instance).into_iter().collect()
                    }
                };
                for change in &changes {
                    apply(change)?;
                }
            }
        })();

        // Wakes the browsers from their reads, so the scope can end.
        for handle in &handles {
            let _ = handle.shutdown(Shutdown::Both);
        }
        outcome
    })?;
    Ok(boxes)
}
