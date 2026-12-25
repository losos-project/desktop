//! What libvirt says of the machines, over a read-only connection.

use std::net::IpAddr;
use std::process::Command;

use losos_boxes::{machine_cid_and_template, MACHINE_TEMPLATE};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use tracing::debug;

/// The address libvirt's DHCP gave the machine `name` on its network.
pub(super) fn machine_address(name: &str) -> Result<IpAddr> {
    let output = virsh(&["domifaddr", name, "--source", "lease"])?;
    output
        .lines()
        .filter_map(|line| line.split_whitespace().nth(3))
        .filter_map(|cidr| cidr.split('/').next()?.parse::<IpAddr>().ok())
        .min_by_key(IpAddr::is_ipv6)
        .ok_or_else(|| miette!("libvirt has no address for the machine {name} yet"))
}

/// The name of the running machine at vsock address `cid`, if libvirt has
/// it as made from the LosOS boxes template. A read-only connection, which
/// every account has, is enough to ask.
pub(super) fn machine_at(cid: u32) -> Result<Option<String>> {
    for name in virsh(&["list", "--name"])?
        .lines()
        .filter(|n| !n.is_empty())
    {
        let xml = match virsh(&["dumpxml", name]) {
            Ok(xml) => xml,
            // It stopped between the two calls.
            Err(e) => {
                debug!(%name, error = ?e, "skipped");
                continue;
            }
        };
        if let (Some(at), template) = machine_cid_and_template(&xml) {
            if at == cid {
                return Ok((template == Some(MACHINE_TEMPLATE)).then(|| name.to_owned()));
            }
        }
    }
    Ok(None)
}

/// virsh on a read-only connection, which every account has.
pub(super) fn virsh(args: &[&str]) -> Result<String> {
    let output = Command::new("virsh")
        .args(["-r", "-q"])
        .args(args)
        .output()
        .into_diagnostic()
        .wrap_err("cannot run virsh")?;
    if !output.status.success() {
        bail!(
            "virsh {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
