//! What `nft` and `ip` print, read back: the ports and MACs in the table,
//! the ports that are gone, and the bridge's addresses.

use std::process::{Command, Stdio};

use super::changes::forget;
use super::{BRIDGE, TABLE};
use crate::domain::is_mac;

/// The current port-to-MAC map, as nftables prints it.
pub fn port_macs(listing: &str) -> Vec<(String, String)> {
    let mut owners = Vec::new();
    let mut inside = false;
    for line in listing.lines() {
        let line = line.trim();
        if line.starts_with("elements = {") {
            inside = true;
        }
        if inside {
            let elements = line
                .strip_prefix("elements = {")
                .unwrap_or(line)
                .trim_end_matches('}')
                .trim();
            for element in elements.split(',') {
                // A verdict-typed map prints every element's verdict
                // after its key, and this one's key is a port with the
                // MAC registered for it.
                let Some((key, _verdict)) = element.split_once(" : ") else {
                    continue;
                };
                let mut words = key.trim().split(" . ");
                let (port, mac) = (words.next(), words.next());
                if let (Some(port), Some(mac)) = (port, mac) {
                    let port = port.trim().trim_matches('"');
                    let mac = mac.trim().to_ascii_lowercase();
                    if crate::domain::is_port(port) && is_mac(&mac) {
                        owners.push((port.to_owned(), mac));
                    }
                }
            }
        }
        if inside && line.ends_with('}') {
            inside = false;
        }
    }
    owners
}

/// Reads the current port-to-MAC bindings from nftables.
pub fn current_port_macs() -> std::io::Result<Vec<(String, String)>> {
    let listing = Command::new("nft")
        .args(["list", "map", "bridge", TABLE, "macs"])
        .stderr(Stdio::null())
        .output()?;
    if !listing.status.success() {
        return Err(std::io::Error::other(format!(
            "nft exited with {}",
            listing.status
        )));
    }
    Ok(port_macs(&String::from_utf8_lossy(&listing.stdout)))
}

/// Every port named in the table, from `nft list table` output.
pub fn named(listing: &str) -> Vec<String> {
    let mut ports = Vec::new();
    let mut inside = false;
    for line in listing.lines() {
        let line = line.trim();
        if line.starts_with("elements = {") {
            inside = true;
        }
        if !inside {
            continue;
        }
        ports.extend(
            line.split('"')
                .skip(1)
                .step_by(2)
                .filter(|p| !p.is_empty())
                .map(str::to_owned),
        );
        if line.ends_with('}') {
            inside = false;
        }
    }
    ports
}

/// The changes that take out every port that is no longer there. libvirt
/// hands a stopping machine's hook its definition with the names it made
/// up, `vnet0` and on, already cleared, so a machine stopping cannot say
/// which ports were its own; the ports gone from the host were.
pub fn forget_gone() -> String {
    let Some(listing) = Command::new("nft")
        .args(["list", "table", "bridge", TABLE])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
    else {
        return String::new();
    };
    let gone: Vec<String> = named(&String::from_utf8_lossy(&listing.stdout))
        .into_iter()
        .filter(|port| !std::path::Path::new("/sys/class/net").join(port).exists())
        .collect();
    let mut script = String::new();
    // The pairs the table still holds for the gone ports, by which their
    // entries in the two maps are destroyed; the sets go by port alone.
    let pairs: Vec<(String, String)> = port_macs(&String::from_utf8_lossy(&listing.stdout))
        .into_iter()
        .filter(|(port, _)| gone.contains(port))
        .collect();
    forget(&mut script, &gone, &pairs);
    script
}

/// The bridge's own addresses, where its DHCP and DNS answer, from
/// `ip -o addr show` output.
pub fn gateways(ip_output: &str) -> String {
    let mut script =
        format!("flush set bridge {TABLE} gateway4\nflush set bridge {TABLE} gateway6\n");
    for line in ip_output.lines() {
        let mut words = line.split_whitespace();
        while let Some(word) = words.next() {
            let set = match word {
                "inet" => "gateway4",
                "inet6" => "gateway6",
                _ => continue,
            };
            let Some(address) = words.next().and_then(|a| a.split('/').next()) else {
                continue;
            };
            if address.parse::<std::net::IpAddr>().is_ok() {
                script.push_str(&format!(
                    "add element bridge {TABLE} {set} {{ {address} }}\n"
                ));
            }
        }
    }
    script
}

/// The bridge's addresses now, or nothing while it is not there.
pub fn current_gateways() -> String {
    Command::new("ip")
        .args(["-o", "addr", "show", "dev", BRIDGE])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| gateways(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}
