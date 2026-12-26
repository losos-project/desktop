//! The LosOS boxes machine, as the host's side of its services knows it.

use std::net::IpAddr;

use losos_boxes::MACHINE_TEMPLATE;
use losos_machines::{Machine, Machines};
use miette::{bail, miette, IntoDiagnostic, Result};

/// The address libvirt's DHCP gave the machine `name` on its network.
pub(super) fn machine_address(name: &str) -> Result<IpAddr> {
    let addresses = Machines::look()
        .and_then(|machines| machines.addresses(name))
        .into_diagnostic()?;
    addresses
        .into_iter()
        .min_by_key(IpAddr::is_ipv6)
        .ok_or_else(|| miette!("libvirt has no address for the machine {name} yet"))
}

/// The running machine at vsock address `cid`, if it was made from the LosOS
/// boxes template. Every account may ask.
pub(super) fn machine_at(cid: u32) -> Result<Option<Machine>> {
    let machine = Machines::look()
        .and_then(|machines| machines.at(cid))
        .into_diagnostic()?;
    Ok(machine.filter(|machine| machine.template.as_deref() == Some(MACHINE_TEMPLATE)))
}

/// The machine's UUID, to name a file by: hex and dashes, and nothing else.
pub(super) fn uuid(machine: &Machine) -> Result<&str> {
    let uuid = machine.uuid.as_str();
    if !uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        bail!("libvirt gave {} the UUID {uuid:?}", machine.name);
    }
    Ok(uuid)
}
