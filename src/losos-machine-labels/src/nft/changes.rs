//! The changes to the table's sets and maps for a machine, its MACs and its
//! addresses.

use std::net::Ipv4Addr;

use super::{LABELS, OTHER_SETS, TABLE};
use crate::domain::Machine;

/// Takes `ports` out of every set they are in, which a port of a machine
/// gone since may still be: libvirt names the next machine's card the
/// same. Their entries in the maps go too, by the exact `pairs` a check
/// of the table's elements holds — concat keys cannot be destroyed
/// partly (`nft -c` accepts the shortened form, running nft does not).
/// The IPv4 ownership map needs no destroy here: its refreshes flush and
/// rebuild it from live ports, and a port no packet can enter on does
/// nothing until then.
pub(super) fn forget(ports: &[String], pairs: &[(String, String)]) -> String {
    let mut script = String::new();
    for port in ports {
        for set in LABELS.iter().chain(OTHER_SETS.iter()) {
            script.push_str(&destroy(set, &format!("\"{port}\"")));
        }
    }
    for (port, mac) in pairs {
        script.push_str(&destroy("macs", &format!("\"{port}\" . {mac}")));
    }
    script
}

/// Adds `element` to a set or a map of the table.
pub(super) fn add(to: &str, element: &str) -> String {
    format!("add element bridge {TABLE} {to} {{ {element} }}\n")
}

/// Takes `element` out of a set or a map of the table, if it is there.
fn destroy(from: &str, element: &str) -> String {
    format!("destroy element bridge {TABLE} {from} {{ {element} }}\n")
}

/// Lets `port`'s card answer ARP for the address its lease gave it.
fn add_arp(port: &str, mac: &str, address: Ipv4Addr) -> String {
    add("arp4", &format!("\"{port}\" . {mac} . {address} : accept"))
}

/// The changes for `machine` having started.
pub fn started(machine: &Machine) -> String {
    unassign(machine) + &register(machine)
}

/// Adds a machine to an empty table, as during a full reload.
pub fn register(machine: &Machine) -> String {
    let mut script = mac_bindings(machine);
    for port in &machine.ports {
        let port = format!("\"{port}\"");
        script.push_str(&add(machine.group.set(), &port));
        if machine.group.trusted() {
            script.push_str(&add("trusted", &port));
        }
    }
    script
}

/// Adds the MAC bindings before a guest starts, without granting a label.
pub fn mac_bindings(machine: &Machine) -> String {
    let mut script = String::new();
    for (mac, port) in &machine.macs {
        script.push_str(&add("mac_bound", &format!("\"{port}\"")));
        script.push_str(&add("macs", &format!("\"{port}\" . {mac} : accept")));
    }
    script
}

/// Removes any previous policy and address binding for a machine's ports.
pub fn unassign(machine: &Machine) -> String {
    forget(&machine.ports, &machine_pairs(machine))
}

/// A machine's port-and-MAC pairs, as the maps are keyed.
fn machine_pairs(machine: &Machine) -> Vec<(String, String)> {
    machine
        .macs
        .iter()
        .map(|(mac, port)| (port.clone(), mac.clone()))
        .collect()
}

/// Replaces the port-to-IPv4 bindings from current DHCP leases.
pub fn arp_owners(ports: &[(String, String)], leases: &[(String, Ipv4Addr)]) -> String {
    let leases: std::collections::HashMap<_, _> = leases.iter().cloned().collect();
    let mut script = format!("flush map bridge {TABLE} arp4\n");
    for (port, mac) in ports {
        if let Some(address) = leases.get(mac) {
            script.push_str(&add_arp(port, mac, *address));
        }
    }
    script
}

/// Adds a machine's current leases after its port bindings have changed.
pub fn arp_bindings(machine: &Machine, leases: &[(String, Ipv4Addr)]) -> String {
    let leases: std::collections::HashMap<_, _> = leases.iter().cloned().collect();
    let mut script = String::new();
    for (mac, port) in &machine.macs {
        if let Some(address) = leases.get(mac) {
            script.push_str(&add_arp(port, mac, *address));
        }
    }
    script
}

/// The changes for `machine` having stopped.
pub fn stopped(machine: &Machine) -> String {
    unassign(machine)
}
