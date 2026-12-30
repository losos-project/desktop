//! The machines devices go to, as libvirt runs them.
//!
//! The service machines (the USB, Bluetooth, network and files machines)
//! are libvirt's, defined at boot from the NixOS configuration and hidden
//! from the Machines app. A disposable machine is a transient copy of the
//! template definition the NixOS configuration writes, under a name and
//! vsock address of its own: libvirt forgets a transient machine when it
//! stops, and it has no disk to keep anything on, so a device's machine is
//! gone, and all it saw, once the device is.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use losos_machines::{Machines, Result as Asked};

use crate::usb::Device;

/// Does `what` over a connection of its own, as libvirt may have been
/// restarted since the last device came.
fn manage<T>(what: impl FnOnce(&Machines) -> Asked<T>) -> io::Result<T> {
    Machines::manage()
        .and_then(|machines| what(&machines))
        .map_err(io::Error::other)
}

/// A device on one of the host's own ports, as libvirt passes it through:
/// QEMU opens it through usbfs, configured already (`Device::configure`).
#[must_use]
pub fn hostdev(device: &Device) -> String {
    format!(
        "<hostdev mode='subsystem' type='usb' managed='yes'>\
         <source startupPolicy='optional'><address bus='{}' device='{}'/></source>\
         </hostdev>",
        device.busnum, device.devnum
    )
}

/// Plugs a host port's device into a running machine.
///
/// # Errors
/// When libvirt cannot be asked or refuses.
pub fn attach(machine: &str, device: &Device) -> io::Result<()> {
    manage(|machines| machines.plug(machine, &hostdev(device)))
}

/// Unplugs it again. A device that was pulled out is unplugged by QEMU
/// already, which is not a failure.
///
/// # Errors
/// When libvirt cannot be asked or refuses for another reason.
pub fn detach(machine: &str, device: &Device) -> io::Result<()> {
    manage(|machines| machines.unplug(machine, &hostdev(device)))
}

/// Starts a disposable machine from `template`, a domain definition with
/// @NAME@, @CID@, @TYPE@ and @CPU@ left to fill.
///
/// # Errors
/// When `template` cannot be read, or libvirt does not start the machine.
pub fn start_disposable(template: &Path, name: &str, cid: u32) -> io::Result<()> {
    // KVM and the host's CPU when the host has KVM, QEMU's emulation of its
    // own otherwise.
    let (kind, cpu) = if Path::new("/dev/kvm").exists() {
        ("kvm", "<cpu mode='host-passthrough'/>")
    } else {
        ("qemu", "<cpu mode='maximum'/>")
    };
    let xml = fs::read_to_string(template)?
        .replace("@NAME@", name)
        .replace("@CID@", &cid.to_string())
        .replace("@TYPE@", kind)
        .replace("@CPU@", cpu);
    manage(|machines| machines.start_once(&xml))
}

/// Starts or stops a service machine's unit, without waiting for it.
///
/// # Errors
/// When systemctl cannot be run or fails.
pub fn unit(action: &str, unit: &str) -> io::Result<()> {
    let status = Command::new("systemctl")
        .args([action, "--no-block", unit])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "systemctl {action} {unit} failed"
        )))
    }
}

/// Stops one, which libvirt then forgets.
///
/// # Errors
/// When libvirt cannot be asked or refuses.
pub fn destroy(name: &str) -> io::Result<()> {
    manage(|machines| machines.stop_now(name))
}

/// Disposable machines left from a router that stopped, by name.
///
/// # Errors
/// When libvirt cannot be asked.
pub fn running(prefix: &str) -> io::Result<Vec<String>> {
    let running = manage(Machines::running)?;
    Ok(running
        .into_iter()
        .map(|machine| machine.name)
        .filter(|name| name.starts_with(prefix))
        .collect())
}
