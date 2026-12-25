//! The changes to the table's sets and maps for a machine, its MACs and its
//! addresses.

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
pub(super) fn forget(script: &mut String, ports: &[String], pairs: &[(String, String)]) {
    for port in ports {
        for set in LABELS.iter().chain(OTHER_SETS.iter()) {
            script.push_str(&format!(
                "destroy element bridge {TABLE} {set} {{ \"{port}\" }}\n"
            ));
        }
    }
    for (port, mac) in pairs {
        script.push_str(&format!(
            "destroy element bridge {TABLE} macs {{ \"{port}\" . {mac} }}\n"
        ));
    }
}

/// The changes for `machine` having started.
pub fn started(machine: &Machine) -> String {
    let mut script = unassign(machine);
    script.push_str(&register(machine));
    script
}

/// Adds a machine to an empty table, as during a full reload.
pub fn register(machine: &Machine) -> String {
    let mut script = mac_bindings(machine);
    for port in &machine.ports {
        script.push_str(&format!(
            "add element bridge {TABLE} {} {{ \"{port}\" }}\n",
            machine.group.set()
        ));
        if machine.group.trusted() {
            script.push_str(&format!(
                "add element bridge {TABLE} trusted {{ \"{port}\" }}\n"
            ));
        }
    }
    script
}

/// Adds the MAC bindings before a guest starts, without granting a label.
pub fn mac_bindings(machine: &Machine) -> String {
    let mut script = String::new();
    for (mac, port) in &machine.macs {
        script.push_str(&format!(
            "add element bridge {TABLE} mac_bound {{ \"{port}\" }}\n"
        ));
        script.push_str(&format!(
            "add element bridge {TABLE} macs {{ \"{port}\" . {mac} : accept }}\n"
        ));
    }
    script
}

/// Removes any previous policy and address binding for a machine's ports.
pub fn unassign(machine: &Machine) -> String {
    let mut script = String::new();
    forget(&mut script, &machine.ports, &machine_pairs(machine));
    script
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
pub fn arp_owners(ports: &[(String, String)], leases: &[(String, std::net::Ipv4Addr)]) -> String {
    let leases: std::collections::HashMap<_, _> = leases.iter().cloned().collect();
    let mut script = format!("flush map bridge {TABLE} arp4\n");
    for (port, mac) in ports {
        if let Some(address) = leases.get(mac) {
            script.push_str(&format!(
                "add element bridge {TABLE} arp4 {{ \"{port}\" . {mac} . {address} : accept }}\n"
            ));
        }
    }
    script
}

/// Adds a machine's current leases after its port bindings have changed.
pub fn arp_bindings(machine: &Machine, leases: &[(String, std::net::Ipv4Addr)]) -> String {
    let leases: std::collections::HashMap<_, _> = leases.iter().cloned().collect();
    let mut script = String::new();
    for (mac, port) in &machine.macs {
        if let Some(address) = leases.get(mac) {
            script.push_str(&format!(
                "add element bridge {TABLE} arp4 {{ \"{port}\" . {mac} . {address} : accept }}\n"
            ));
        }
    }
    script
}

/// The changes for `machine` having stopped.
pub fn stopped(machine: &Machine) -> String {
    let mut script = String::new();
    forget(&mut script, &machine.ports, &machine_pairs(machine));
    script
}
