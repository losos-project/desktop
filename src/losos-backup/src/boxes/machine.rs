//! The LosOS boxes machines this computer has, as libvirt lists them, and
//! `losos-machine`, which starts and stops them.

use std::{
    process::{Command, Stdio},
    time::Duration,
};

use crate::Error;

/// The template a LosOS boxes machine is made from, as losos-machine records it in
/// the machine's libvirt definition.
pub const MACHINE_TEMPLATE: &str = "losos-boxes";

/// How long a LosOS boxes machine started for a run has to find the box.
pub const MACHINE_WAIT: Duration = Duration::from_secs(300);

/// The template losos-machine recorded in a machine's libvirt definition
/// (`<pm:template name='losos-boxes' .../>`).
pub fn machine_template(xml: &str) -> Option<&str> {
    let at = xml.find(":template ").or_else(|| xml.find("<template "))?;
    let rest = &xml[at..xml[at..].find('>').map_or(xml.len(), |end| at + end)];
    let value = &rest[rest.find("name=")? + "name=".len()..];
    let quote = value.chars().next().filter(|q| *q == '\'' || *q == '"')?;
    let value = &value[1..];
    Some(&value[..value.find(quote)?])
}

fn virsh(args: &[&str]) -> Option<String> {
    let output = Command::new("virsh")
        .args(["-r", "-q", "-c", "qemu:///system"])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The LosOS boxes machines this host has, running or not, by name.
pub fn machines() -> Vec<String> {
    let Some(names) = virsh(&["list", "--all", "--name"]) else {
        return Vec::new();
    };
    names
        .lines()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .filter(|n| {
            virsh(&["dumpxml", "--inactive", n])
                .is_some_and(|xml| machine_template(&xml) == Some(MACHINE_TEMPLATE))
        })
        .map(str::to_owned)
        .collect()
}

/// Whether libvirt has `name` running.
pub fn machine_running(name: &str) -> bool {
    virsh(&["domstate", name]).is_some_and(|s| s.trim() == "running")
}

/// Runs `losos-machine <verb> <name>`.
pub fn machine_command(verb: &str, name: &str) -> Result<(), Error> {
    let output = Command::new("losos-machine")
        .args([verb, name])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("cannot run losos-machine: {e}")))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let last = stderr.lines().rev().find(|l| !l.trim().is_empty());
        Err(Error::new(format!(
            "losos-machine {verb} {name} failed: {}",
            last.unwrap_or("no reason given").trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_template_pm_recorded() {
        let xml = "<domain>\n  <metadata>\n    <pm:machine xmlns:pm='https://losos.dasmat.us/pm'>\n      <pm:template name='losos-boxes' digest='0123abcd'/>\n    </pm:machine>\n  </metadata>\n</domain>";
        assert_eq!(machine_template(xml), Some("losos-boxes"));
        assert_eq!(
            machine_template("<template name=\"losos-guest\"/>"),
            Some("losos-guest")
        );
        assert_eq!(machine_template("<domain/>"), None);
    }
}
