//! The nftables table that keeps machines apart by label, and the changes a
//! machine starting or stopping makes to it.
//!
//! It filters in the bridge family, on libvirt's `default` network's
//! bridge, between the machines' own ports: libvirt's NAT sees only what
//! the bridge hands up to the host, so machines on the same bridge reach
//! each other past it, and a rule there could not tell which machine a
//! packet came from anyway. Here each port is one machine's card.
//!
//! Every rule fails closed. A card no hook has named yet, from a machine
//! started before the table was loaded or one plugged into a running
//! machine, is blocked until its MAC is registered by the next hook.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::domain::LABELS;

mod changes;
mod listing;
mod table;

pub use changes::{arp_bindings, arp_owners, mac_bindings, register, started, stopped, unassign};
pub use listing::{current_gateways, current_port_macs, forget_gone};
pub use table::table;

/// The table, in the bridge family.
pub const TABLE: &str = "losos-machine-labels";

/// libvirt's `default` network's bridge, the one pm puts every machine on
/// (libvirt.nix). Other bridges, libvirt's or not, are left alone.
pub const BRIDGE: &str = "virbr0";

/// The sets beside the labels'.
const OTHER_SETS: [&str; 4] = ["unlabelled", "boxes", "trusted", "mac_bound"];

/// Whether the table is loaded.
pub fn loaded() -> bool {
    Command::new("nft")
        .args(["list", "table", "bridge", TABLE])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Runs `script` as one transaction.
pub fn apply(script: &str) -> std::io::Result<()> {
    let mut nft = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .spawn()?;
    nft.stdin
        .take()
        .expect("stdin is piped")
        .write_all(script.as_bytes())?;
    let status = nft.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("nft exited with {status}")))
    }
}

#[cfg(test)]
mod tests;
