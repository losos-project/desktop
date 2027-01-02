//! mDNS between the host and the networks this machine joins, as Avahi's
//! reflector does: what one side multicasts to 224.0.0.251:5353, the other
//! sides hear, sent from this machine. The host is on no network of its own,
//! and its resolved finds a LosOS box's `.local` name, and the boxes
//! machine its `_losos._tcp`, through this. Never in schizo mode, where
//! nothing of the host's reaches the local network.

mod readdress;
mod socket;

use std::io;
use std::net::Ipv4Addr;

use tracing::{debug, warn};

use crate::daemon::Shared;
use readdress::Readdress;
use socket::{membership, receive, send_on, socket};

fn index_of(name: &str) -> Option<u32> {
    std::fs::read_to_string(format!("/sys/class/net/{name}/ifindex"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Reflects mDNS between the host's link and the cards for as long as the
/// machine runs, following the cards as they come and go.
pub fn reflect(shared: &Shared) {
    let socket = match socket() {
        Ok(s) => s,
        Err(e) => {
            warn!(error = %e, "no mDNS between the host and the networks");
            return;
        }
    };
    let mut joined: Vec<u32> = Vec::new();
    let mut buf = vec![0u8; 9000];
    loop {
        // Which interfaces, now: the host's link and every card with an
        // address, or none in schizo mode.
        let (up, cards) = shared.mdns_links();
        let mut want: Vec<u32> = Vec::new();
        let up = up.and_then(|u| index_of(&u));
        let cards: Vec<(u32, Ipv4Addr)> = cards
            .into_iter()
            .filter_map(|(name, address)| Some((index_of(&name)?, address)))
            .collect();
        if let Some(up) = up {
            if !cards.is_empty() {
                want.push(up);
                want.extend(cards.iter().map(|(index, _)| *index));
            }
        }
        for index in joined.iter().filter(|i| !want.contains(i)) {
            let _ = membership(&socket, *index, false);
        }
        joined.retain(|i| want.contains(i));
        for index in &want {
            if !joined.contains(index) && membership(&socket, *index, true).is_ok() {
                joined.push(*index);
            }
        }

        let (n, from, sender) = match receive(&socket, &mut buf) {
            Ok(got) => got,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(e) => {
                debug!(error = %e, "mDNS");
                continue;
            }
        };
        let Some(up) = up else { continue };
        if !joined.contains(&from) {
            continue;
        }
        // From a network to the host only, so one network's names do not leak
        // onto another; from the host to every network, by this machine's
        // address there.
        if from != up {
            if let Err(e) = send_on(&socket, up, &buf[..n]) {
                debug!(error = %e, up, "mDNS");
            }
            continue;
        }
        for (card, address) in cards.iter().filter(|(card, _)| joined.contains(card)) {
            let mut packet = buf[..n].to_vec();
            Readdress::run(&mut packet, sender, *address);
            if let Err(e) = send_on(&socket, *card, &packet) {
                debug!(error = %e, card, "mDNS");
            }
        }
    }
}
