//! The whole table made again: empty, from the running machines, or only
//! its DHCP addresses.

use std::io::Read;
use std::thread::sleep;
use std::time::Duration;

use losos_machine_leases::{LeaseFile, Leases};
use losos_machines::Machines;
use miette::IntoDiagnostic;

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
    let leases = LeaseFile::default().snapshot().into_diagnostic()?;
    let definitions = Machines::look()
        .and_then(|machines| machines.definitions())
        .into_diagnostic()?;
    let mut script = nft::table();
    script.push_str(&nft::current_gateways());
    let mut ports = std::collections::BTreeMap::new();
    for definition in definitions {
        match domain::read(&definition) {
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
            Err(e) => tracing::warn!("{e}"),
        }
    }
    script.push_str(&nft::arp_owners(
        &ports.into_iter().collect::<Vec<_>>(),
        Leases::read(&leases).pairs(),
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
/// dnsmasq rewrites the file in place, and systemd does not watch it while
/// this runs: go on until it stays the same.
pub(super) fn refresh_arp() -> miette::Result<()> {
    let mut leases = LeaseFile::default().snapshot().into_diagnostic()?;
    loop {
        with_lock("locked-arp", &[], &leases)?;
        sleep(Duration::from_millis(500));
        let now = LeaseFile::default().snapshot().into_diagnostic()?;
        if now == leases {
            return Ok(());
        }
        leases = now;
    }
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
    if read_generation()? != expected_generation
        || LeaseFile::default().snapshot().into_diagnostic()? != expected_leases
    {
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
    if LeaseFile::default().snapshot().into_diagnostic()? != leases {
        tracing::info!("discarding stale DHCP lease snapshot");
        return Ok(());
    }
    advance_generation()?;
    // Ports gone since the last time drop their bindings here too, so a
    // card named the same as a gone one does not inherit them.
    let mut script = nft::forget_gone();
    script.push_str(&nft::arp_owners(
        &nft::current_port_macs().into_diagnostic()?,
        Leases::read(&leases).pairs(),
    ));
    nft::apply(&script).into_diagnostic()
}
