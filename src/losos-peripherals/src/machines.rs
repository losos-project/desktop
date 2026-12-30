//! The machines devices go to, each a systemd unit that runs QEMU.
//!
//! The service machines (the USB, Bluetooth, network and files machines) are
//! units of the NixOS configuration, hidden from the Machines app. A
//! disposable machine is an instance of a template unit, named by its vsock
//! address: it has no disk to keep anything on, so a device's machine is
//! gone, and all it saw, once the device is.

use std::io;
use std::process::Command;
use std::time::Duration;

use losos_vm::{Monitor, UsbDevice};

use crate::usb::Device;

/// Which of the host's USB devices it is, for QEMU.
fn on_the_host(device: &Device) -> UsbDevice {
    UsbDevice {
        bus: device.busnum,
        number: device.devnum,
    }
}

/// Plugs a host port's device into a running machine: QEMU is handed it
/// open, configured already (`Device::configure`).
///
/// # Errors
/// When the machine does not run yet, or QEMU refuses.
pub fn attach(machine: &str, device: &Device) -> io::Result<()> {
    // One started just now listens within moments.
    Monitor::soon(machine, Duration::from_secs(2))
        .and_then(|mut monitor| monitor.plug_usb(on_the_host(device)))
        .map_err(io::Error::other)
}

/// Unplugs it again. A device that is gone already is not a failure.
///
/// # Errors
/// When the machine does not run, or QEMU refuses.
pub fn detach(machine: &str, device: &Device) -> io::Result<()> {
    Monitor::of(machine)
        .and_then(|mut monitor| monitor.unplug_usb(on_the_host(device)))
        .map_err(io::Error::other)
}

/// Starts the disposable machine at the vsock address `cid`, from the
/// template unit `template`.
///
/// # Errors
/// When its QEMU does not start.
pub fn start_disposable(template: &str, cid: u32) -> io::Result<()> {
    systemctl(&["start", &format!("{template}@{cid}.service")])
}

/// Ends the disposable machine at `cid`, whichever its kind is, or all of them.
///
/// # Errors
/// When systemd does not stop it.
pub fn end_disposable(cid: Option<u32>) -> io::Result<()> {
    let instance = cid.map_or_else(|| "*".to_owned(), |cid| cid.to_string());
    systemctl(&["stop", &format!("losos-disposable-*@{instance}.service")])
}

/// Starts or stops a service machine's unit, without waiting for it.
///
/// # Errors
/// When systemctl cannot be run or fails.
pub fn unit(action: &str, unit: &str) -> io::Result<()> {
    systemctl(&[action, "--no-block", unit])
}

fn systemctl(arguments: &[&str]) -> io::Result<()> {
    if Command::new("systemctl")
        .args(arguments)
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "systemctl {} failed",
            arguments.join(" ")
        )))
    }
}
