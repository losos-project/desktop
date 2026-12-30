//! What the kernel may do with a device, once the router has judged it.
//!
//! The kernel starts every device unauthorized, which it configures on no
//! port, claimed or not, and the router authorizes each it has judged.
//! peripherals-router.nix undoes this when the router stops.

// A port the host's own device is in is not claimed (ports.rs). The hub
// driver waits a tenth of a second for the port to settle after that device
// goes, with the hub locked, and enumerates what it then finds, so a device
// swapped in by then is there before the port is claimed again.

use std::fs;
use std::io;
use std::path::Path;

use super::Ports;
use crate::usb::Device;

impl Ports {
    /// Has the kernel leave new devices alone until they are allowed, by a
    /// root hub's `authorized_default` or usbcore's for all to come.
    ///
    /// # Errors
    /// When the kernel does not take it.
    pub fn ask_first(default: &Path) -> io::Result<()> {
        fs::write(default, "0")
    }
}

impl Device {
    /// Whether it is still the device at sysfs `dir`, and not one that came
    /// to its port since: each is given the next number on its bus.
    #[must_use]
    pub fn is_still_at(&self, dir: &Path) -> bool {
        fs::read_to_string(dir.join("devnum"))
            .is_ok_and(|number| number.trim() == self.devnum.to_string())
    }

    /// Allows the device at sysfs `dir`, as it was judged, to be used. Its
    /// port is still claimed, so this alone configures nothing.
    ///
    /// # Errors
    /// When it is gone, or another took its port, which waits its own turn.
    pub fn allow(&self, dir: &Path) -> io::Result<()> {
        let allowed = dir.join("authorized");
        if self.is_still_at(dir) && fs::read_to_string(&allowed)?.trim() == "0" {
            fs::write(&allowed, "1")?;
        }
        if self.is_still_at(dir) {
            Ok(())
        } else {
            Err(io::Error::other("it is gone"))
        }
    }

    /// Configures the device at sysfs `dir` as it was judged, as the kernel
    /// would have: interfaces appear and their drivers bind.
    ///
    /// # Errors
    /// When it is gone, or the kernel does not configure it.
    pub fn configure(&self, dir: &Path) -> io::Result<()> {
        if !self.is_still_at(dir) {
            return Err(io::Error::other("it is gone"));
        }
        // Empty while it is in none. 0 is one a few devices number so.
        let value = dir.join("bConfigurationValue");
        let wanted = self.configuration.to_string();
        if fs::read_to_string(&value)?.trim() == wanted {
            return Ok(());
        }
        fs::write(value, wanted)
    }
}
