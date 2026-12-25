//! libvirt's hook: the changes for one machine starting or stopping.

use std::io::Read;

use miette::IntoDiagnostic;

use crate::leases::Leases;
use crate::lock::{advance_generation, with_lock};
use crate::{domain, nft};

/// Serializes a lifecycle update without making libvirt wait on a lock while
/// the sync command is reading domain definitions.
pub(super) fn hook(operation: &str) -> miette::Result<()> {
    if !matches!(
        operation,
        "prepare" | "started" | "reconnect" | "attach" | "stopped" | "release"
    ) {
        return Ok(());
    }
    let mut xml = Vec::new();
    std::io::stdin().read_to_end(&mut xml).into_diagnostic()?;
    with_lock("locked-hook", &[operation], &xml)
}

/// Ensures every hook sees a baseline filter before it lets a machine start.
pub(super) fn locked_hook(operation: &str) -> miette::Result<()> {
    advance_generation()?;
    let mut xml = String::new();
    std::io::stdin()
        .read_to_string(&mut xml)
        .into_diagnostic()?;
    let baseline_missing = !nft::loaded();
    if baseline_missing {
        let mut baseline = nft::table();
        baseline.push_str(&nft::current_gateways());
        nft::apply(&baseline).into_diagnostic()?;
    }
    let started = matches!(operation, "started" | "reconnect" | "attach");
    if matches!(operation, "prepare") {
        let machine = match domain::read(&xml) {
            Ok(machine) => machine,
            Err(error) => {
                tracing::warn!("{error}");
                return Ok(());
            }
        };
        nft::apply(&nft::unassign(&machine)).into_diagnostic()?;
        let mut script = nft::mac_bindings(&machine);
        script.push_str(&nft::arp_bindings(&machine, &hook_leases()));
        match nft::apply(&script) {
            Ok(()) => {}
            Err(error) => tracing::warn!("cannot register machine ports: {error}"),
        }
        return Ok(());
    }

    let machine = match domain::read(&xml) {
        Ok(machine) => machine,
        Err(error) => {
            tracing::warn!("{error}");
            return Ok(());
        }
    };
    if started {
        nft::apply(&nft::unassign(&machine)).into_diagnostic()?;
        let mut script = nft::current_gateways();
        script.push_str(&nft::started(&machine));
        script.push_str(&nft::arp_bindings(&machine, &hook_leases()));
        match nft::apply(&script) {
            Ok(()) => tracing::info!(
                group = machine.group.set(),
                ports = ?machine.ports,
                "added"
            ),
            Err(error) => tracing::warn!("cannot change the table: {error}"),
        }
    } else {
        let mut script = nft::stopped(&machine);
        script.push_str(&nft::forget_gone());
        match nft::apply(&script) {
            Ok(()) => tracing::info!(
                group = machine.group.set(),
                ports = ?machine.ports,
                "removed"
            ),
            Err(error) => tracing::warn!("cannot change the table: {error}"),
        }
    }
    Ok(())
}

fn hook_leases() -> Vec<(String, std::net::Ipv4Addr)> {
    match Leases::snapshot().and_then(|record| Leases::read(&record)) {
        Ok(leases) => leases.0,
        Err(error) => {
            tracing::warn!("cannot read DHCP leases: {error}");
            Vec::new()
        }
    }
}
