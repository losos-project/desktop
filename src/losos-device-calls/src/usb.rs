//! usbfs' calls on a hub's ports (`linux/usbdevice_fs.h`).

use std::fs::File;
use std::io;

use crate::device::{Device, Kind};

/// The two port calls: _IOR('U', 24, unsigned int) and _IOR('U', 25,
/// unsigned int). The kernel reads the number, whatever the R says.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Port {
    Claim = 0x8004_5518,
    Release = 0x8004_5519,
}

/// An open USB hub, whose ports can be claimed. The claims last until they
/// are released or this is dropped.
#[derive(Debug)]
pub struct UsbHub(Device);

impl UsbHub {
    /// The hub `node` is, a device under /dev/bus/usb open for writing.
    ///
    /// # Errors
    /// `ENOTTY` when it is not a USB device. One that is not a hub gives the
    /// kernel's error on the first claim.
    pub fn from_node(node: File) -> io::Result<Self> {
        Kind::Usb.check(node).map(Self)
    }

    /// Claims `port`: the kernel leaves what is plugged into it
    /// unconfigured.
    ///
    /// # Errors
    /// `EBUSY` when it is claimed already, and the kernel's other errors.
    pub fn claim(&self, port: u32) -> io::Result<()> {
        self.call(Port::Claim, port)
    }

    /// Gives a claimed `port` back to the kernel.
    ///
    /// # Errors
    /// `ENOENT` when this did not claim it, and the kernel's other errors.
    pub fn release(&self, port: u32) -> io::Result<()> {
        self.call(Port::Release, port)
    }

    fn call(&self, what: Port, port: u32) -> io::Result<()> {
        let mut port: libc::c_uint = port;
        // SAFETY: this is a USB device's node, which takes both requests
        // with a pointer to an unsigned int that it only reads.
        unsafe { self.0.call(what as libc::c_ulong, &mut port) }.map(drop)
    }
}
