//! The LosOS boxes machine, as the host's side of its services knows it.

use std::net::IpAddr;

use losos_boxes::MACHINE_TEMPLATE;
use losos_machine_leases::LeaseFile;
use losos_machines::{Machine, Machines};
use miette::{bail, miette, IntoDiagnostic, Result};

/// The address DHCP gave the running machine `name` on its network.
pub(super) fn machine_address(name: &str) -> Result<IpAddr> {
    let leases = LeaseFile::default().leases().into_diagnostic()?;
    Machines::look()
        .and_then(|machines| machines.definitions())
        .into_diagnostic()?
        .iter()
        .filter(|definition| Machine::read(definition, true).is_ok_and(|m| m.name == name))
        .flat_map(|definition| leases.of(definition))
        .map(IpAddr::from)
        .next()
        .ok_or_else(|| miette!("the machine {name} has no address yet"))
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
