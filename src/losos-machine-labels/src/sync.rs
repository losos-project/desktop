//! The whole table made again: empty, from the running machines, or only
//! its DHCP addresses.

use std::io::Read;
use std::process::Command;

use miette::IntoDiagnostic;

use crate::leases::Leases;
use crate::lock::{advance_generation, read_generation, with_lock};
use crate::{domain, nft};

/// Replaces the table with an empty one, so every card is red until its
/// machine is added.
pub(super) fn locked_load() -> miette::Result<()> {
    advance_generation()?;
    let mut script = nft::table();
    script.push_str(&nft::current_gateways());
    nft::apply(&script).into_diagnostic()
}

/// Rebuilds the table from the running machines, as their hooks would have.
pub(super) fn sync() -> miette::Result<()> {
    let generation = read_generation()?;
    let leases = Leases::snapshot()?;
    let list = Command::new("virsh")
        .args(["-r", "list", "--name"])
        .output()
        .into_diagnostic()?;
    if !list.status.success() {
        return Err(miette::miette!("cannot list libvirt's machines"));
    }
    let mut script = nft::table();
    script.push_str(&nft::current_gateways());
    let mut ports = std::collections::BTreeMap::new();
    for name in String::from_utf8_lossy(&list.stdout)
        .lines()
        .filter(|l| !l.is_empty())
    {
        let xml = Command::new("virsh")
            .args(["-r", "dumpxml", name])
            .output()
            .into_diagnostic()?;
        if !xml.status.success() {
            return Err(miette::miette!("cannot read {name}'s definition"));
        }
        match domain::read(&String::from_utf8_lossy(&xml.stdout)) {
            Ok(machine) => {
                script.push_str(&nft::register(&machine));
                ports.extend(
                    machine
                        .macs
                        .iter()
                        .map(|(mac, port)| (port.clone(), mac.clone())),
                );
            }
            // Left red, which is what a machine nothing can be read of is.
            Err(e) => tracing::warn!(machine = name, "{e}"),
        }
    }
    script.push_str(&nft::arp_owners(
        &ports.into_iter().collect::<Vec<_>>(),
        &Leases::read(&leases)?.0,
    ));

    let mut input = leases;
    let lease_len = input.len().to_string();
    input.extend_from_slice(script.as_bytes());
    with_lock(
        "locked-sync",
        &[&generation.to_string(), &lease_len],
        &input,
    )
}

/// Refreshes DHCP address bindings without deriving labels from live XML.
pub(super) fn refresh_arp() -> miette::Result<()> {
    let leases = Leases::snapshot()?;
    with_lock("locked-arp", &[], &leases)
}

/// Rejects a snapshot if any lifecycle hook or lease update made it stale.
pub(super) fn locked_sync(expected_generation: &str, lease_len: &str) -> miette::Result<()> {
    let lease_len = lease_len
        .parse::<usize>()
        .map_err(|_| miette::miette!("invalid lease snapshot length"))?;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).into_diagnostic()?;
    if input.len() < lease_len {
        return Err(miette::miette!("truncated lease snapshot"));
    }
    let (expected_leases, script) = input.split_at(lease_len);
    let expected_generation = expected_generation.parse::<u64>().into_diagnostic()?;
    if read_generation()? != expected_generation || Leases::snapshot()? != expected_leases {
        tracing::info!("discarding stale machine snapshot");
        return Ok(());
    }
    advance_generation()?;
    nft::apply(std::str::from_utf8(script).into_diagnostic()?).into_diagnostic()
}

/// Updates only the IPv4 ownership map for ports already registered by hooks
/// or a full reload.
pub(super) fn locked_arp() -> miette::Result<()> {
    let mut leases = Vec::new();
    std::io::stdin()
        .read_to_end(&mut leases)
        .into_diagnostic()?;
    if Leases::snapshot()? != leases {
        tracing::info!("discarding stale DHCP lease snapshot");
        return Ok(());
    }
    advance_generation()?;
    // Ports gone since the last time drop their bindings here too, so a
    // card named the same as a gone one does not inherit them.
    let mut script = nft::forget_gone();
    script.push_str(&nft::arp_owners(
        &nft::current_port_macs().into_diagnostic()?,
        &Leases::read(&leases)?.0,
    ));
    nft::apply(&script).into_diagnostic()
}
