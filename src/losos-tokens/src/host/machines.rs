//! Which machine a connection is from, as libvirt says.

use std::process::Command;

use miette::{bail, IntoDiagnostic, Result, WrapErr};
use tracing::debug;

use losos_tokens::domain_cid;

use crate::options::HostOptions;

/// vsock's address for "this kernel", which a test uses for both ends.
const VMADDR_CID_LOCAL: u32 = 1;

/// A machine, as the host reaches it: its name and vsock address.
#[derive(Clone, Debug)]
pub(super) struct Machine {
    pub(super) name: String,
    pub(super) cid: u32,
}

/// The name of the running machine at vsock address `cid`, which libvirt
/// gave it.
pub(super) fn machine_at(cid: u32, options: &HostOptions) -> Result<Option<String>> {
    if cid == VMADDR_CID_LOCAL {
        return Ok(options.loopback.clone());
    }
    for name in virsh(&["list", "--name"])?
        .lines()
        .filter(|n| !n.is_empty())
    {
        match virsh(&["dumpxml", name]) {
            Ok(xml) if domain_cid(&xml) == Some(cid) => return Ok(Some(name.to_owned())),
            Ok(_) => {}
            // It stopped between the two calls.
            Err(e) => debug!(%name, error = ?e, "skipped"),
        }
    }
    Ok(None)
}

/// virsh on a read-only connection, which is all naming a machine needs.
fn virsh(args: &[&str]) -> Result<String> {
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
