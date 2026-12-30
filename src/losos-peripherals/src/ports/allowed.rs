//! What the kernel may do with a device, once the router has judged it.
//!
//! A port the host's own device is in is not claimed (ports.rs). The hub
//! driver waits a tenth of a second for the port to settle after that
//! device goes, with the hub locked, and enumerates what it then finds, so
//! a device swapped in by then is there before the port is claimed again.
//! So the kernel starts every device unauthorized, which it configures on
//! no port, claimed or not, and the router authorizes each it has judged.
//! peripherals-router.nix undoes this when the router stops.

use std::fs;
use std::io;
use std::path::Path;

use crate::usb::Device;

/// Has the kernel leave new devices alone until they are allowed, where
/// `default` says what it starts them with: a root hub's
/// `authorized_default`, or usbcore's for controllers yet to come.
///
/// # Errors
/// When the kernel does not take it.
pub fn ask_first(default: &Path) -> io::Result<()> {
    fs::write(default, "0")
}

/// Whether the device at sysfs `dir` is `device`, and not one that came to
/// its port since: each is given the next number on its bus.
#[must_use]
pub fn is_still(dir: &Path, device: &Device) -> bool {
    fs::read_to_string(dir.join("devnum")).is_ok_and(|n| n.trim() == device.devnum.to_string())
}

impl Device {
    /// Allows the device at sysfs `dir`, as it was judged, to be used. Its
    /// port is still claimed, so this alone configures nothing.
    ///
    /// # Errors
    /// When it is gone, or another took its port, which waits its own turn.
    pub fn allow(&self, dir: &Path) -> io::Result<()> {
        let allowed = dir.join("authorized");
        if is_still(dir, self) && fs::read_to_string(&allowed)?.trim() == "0" {
            fs::write(&allowed, "1")?;
        }
        if is_still(dir, self) {
            Ok(())
        } else {
            Err(io::Error::other("it is gone"))
        }
    }
}

/// Configures the device at sysfs `dir` as `device` was judged, as the
/// kernel would have: interfaces appear and their drivers bind.
///
/// # Errors
/// When it is gone, or the kernel does not configure it.
pub fn configure(dir: &Path, device: &Device) -> io::Result<()> {
    if !is_still(dir, device) {
        return Err(io::Error::other("it is gone"));
    }
    // Empty while it is in none. 0 is one a few devices number so.
    let value = dir.join("bConfigurationValue");
    let wanted = device.configuration.to_string();
    if fs::read_to_string(&value)?.trim() == wanted {
        return Ok(());
    }
    fs::write(value, wanted)
}
