//! The host's own USB ports, held so nothing plugged into them is driven
//! before the router says so.
//!
//! A controller the host keeps (keep.rs) still has ports anything can be
//! plugged into. The kernel would configure each new device at once and
//! bind its drivers: usb-storage, then udev's blkid reading the drive's
//! filesystem, which is what the files machine is there to do instead. So
//! the router claims every port of every hub the host has
//! (`USBDEVFS_CLAIM_PORT`): the kernel still enumerates what is plugged in,
//! reading its descriptors, but leaves it unconfigured, with no interfaces
//! and no drivers, for the router to hand to a machine as it is, which
//! configures it through usbfs with no host driver binding (an owned
//! device's interfaces take none), or to give back to the kernel with its
//! port when the host keeps it. The claims are held by open
//! files, so if the router stops they go with it and the ports behave as
//! they did without it.
//!
//! A port given back is claimed again as soon as its device goes, so that
//! what comes next waits too.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tracing::warn;

use crate::usb::Device;

/// _IOR('U', 24, unsigned int) and _IOR('U', 25, unsigned int), from
/// `linux/usbdevice_fs.h`.
const USBDEVFS_CLAIM_PORT: libc::c_ulong = 0x8004_5518;
const USBDEVFS_RELEASE_PORT: libc::c_ulong = 0x8004_5519;

/// One hub's claimed ports, by the file that holds them.
struct Claim {
    hub: File,
    ports: u32,
}

/// The claims on every hub of the host's, by its name: the router's, and
/// the thread's that hears of devices going while the router is busy.
#[derive(Clone, Default)]
pub struct Ports(Arc<Mutex<HashMap<String, Claim>>>);

impl Ports {
    fn claims(&self) -> MutexGuard<'_, HashMap<String, Claim>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Claims every port of the hub at sysfs `dir`, called `name`, or those
    /// given back since if it is claimed already.
    pub fn claim(&self, dir: &Path, name: &str) {
        let mut claims = self.claims();
        if claims.get(name).is_some_and(|hub| hub.take_all().is_ok()) {
            return;
        }
        // For a hub that was there before this one.
        claims.remove(name);
        match Claim::new(dir) {
            Ok(claim) => {
                claims.insert(name.to_owned(), claim);
            }
            Err(e) => warn!(hub = %name, error = %e, "cannot hold a hub's ports"),
        }
    }

    /// Something is gone: its own ports, if it was a hub, and the one it was
    /// in is held for whatever comes next.
    pub fn gone(&self, busid: &str) {
        self.claims().remove(busid);
        self.hold(busid);
    }

    /// Holds the port a device is in, or was.
    pub fn hold(&self, busid: &str) {
        self.port(busid, Claim::take, "cannot hold a port again");
    }

    /// Gives a device's port back to the kernel for a device the host keeps.
    pub fn give_back(&self, busid: &str) {
        self.port(busid, Claim::give_back, "cannot give a port back");
    }

    fn port(&self, busid: &str, act: fn(&Claim, u32) -> io::Result<()>, failed: &str) {
        let Some((hub, port)) = parent_port(busid) else {
            return;
        };
        if let Some(Err(e)) = self.claims().get(&hub).map(|claim| act(claim, port)) {
            warn!(hub, port, error = %e, "{failed}");
        }
    }
}

fn port_ioctl(hub: &File, request: libc::c_ulong, port: u32) -> io::Result<()> {
    let mut n: libc::c_uint = port;
    if unsafe { libc::ioctl(hub.as_raw_fd(), request as _, &mut n) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

impl Claim {
    /// Claims every port of the hub at sysfs `dir`, such as
    /// /sys/bus/usb/devices/usb1 or /sys/bus/usb/devices/1-2.
    fn new(dir: &Path) -> io::Result<Claim> {
        let attr = |name: &str| fs::read_to_string(dir.join(name)).map(|s| s.trim().to_owned());
        let node = format!(
            "/dev/bus/usb/{:03}/{:03}",
            attr("busnum")?.parse::<u32>().unwrap_or(0),
            attr("devnum")?.parse::<u32>().unwrap_or(0)
        );
        let claim = Claim {
            ports: attr("maxchild")?.parse().unwrap_or(0),
            hub: OpenOptions::new().read(true).write(true).open(&node)?,
        };
        claim
            .take_all()
            .map_err(|e| io::Error::new(e.kind(), format!("{node} {e}")))?;
        Ok(claim)
    }

    fn take_all(&self) -> io::Result<()> {
        (1..=self.ports).try_for_each(|port| {
            self.take(port)
                .map_err(|e| io::Error::new(e.kind(), format!("port {port}: {e}")))
        })
    }

    /// Claims one port again, once what the host kept on it is gone.
    fn take(&self, port: u32) -> io::Result<()> {
        match port_ioctl(&self.hub, USBDEVFS_CLAIM_PORT, port) {
            // Claimed already, by this claim.
            Err(e) if e.raw_os_error() == Some(libc::EBUSY) => Ok(()),
            r => r,
        }
    }

    /// Gives one port back to the kernel, for a device the host keeps: an
    /// interface driver will not bind to a device on a claimed port
    /// (`usb_probe_interface`), not even after a suspend.
    fn give_back(&self, port: u32) -> io::Result<()> {
        match port_ioctl(&self.hub, USBDEVFS_RELEASE_PORT, port) {
            // Not claimed.
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) => Ok(()),
            r => r,
        }
    }
}

/// The hub a device hangs off, by its sysfs name, and its port there:
/// `1-2.3` is port 3 of `1-2`, and `1-2` port 2 of the root hub `usb1`.
#[must_use]
pub fn parent_port(busid: &str) -> Option<(String, u32)> {
    let (bus, ports) = busid.split_once('-')?;
    match ports.rsplit_once('.') {
        Some((_, port)) => Some((
            busid[..busid.len() - port.len() - 1].to_owned(),
            port.parse().ok()?,
        )),
        None => Some((format!("usb{bus}"), ports.parse().ok()?)),
    }
}

/// Whether the device at sysfs `dir` is `device`, and not one that came to
/// its port since: each is given the next number on its bus.
#[must_use]
pub fn is_still(dir: &Path, device: &Device) -> bool {
    fs::read_to_string(dir.join("devnum")).is_ok_and(|n| n.trim() == device.devnum.to_string())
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

#[cfg(test)]
mod tests;
