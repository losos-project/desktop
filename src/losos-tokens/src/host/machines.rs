//! Which machine a connection is from.

use losos_machines::Machines;
use miette::{IntoDiagnostic, Result};

use crate::options::HostOptions;

/// vsock's address for "this kernel", which a test uses for both ends.
const VMADDR_CID_LOCAL: u32 = 1;

/// A machine, as the host reaches it: its name and vsock address.
#[derive(Clone, Debug)]
pub(super) struct Machine {
    pub(super) name: String,
    pub(super) cid: u32,
}

/// The name of the running machine at vsock address `cid`.
pub(super) fn machine_at(cid: u32, options: &HostOptions) -> Result<Option<String>> {
    if cid == VMADDR_CID_LOCAL {
        return Ok(options.loopback.clone());
    }
    let machine = Machines::look()
        .and_then(|machines| machines.at(cid))
        .into_diagnostic()?;
    Ok(machine.map(|machine| machine.name))
}
