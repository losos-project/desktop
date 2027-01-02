//! A running QEMU of `LosOS`'s own, over its monitor: asking the machine to
//! shut down, and plugging network cards, folders, USB devices and disks in and
//! out.

// systemd runs each machine's QEMU (nixos/modules/service-machine-unit.nix),
// whose monitor is a socket only root reaches. Whoever reaches it can have
// that QEMU open any file its user may, so nothing else is given it.

#![forbid(unsafe_code)]

mod disk;
mod error;
mod folder;
mod image;
mod monitor;
mod plug;
mod reach;

pub use disk::Disk;
pub use error::{Error, Result};
pub use folder::Folder;
pub use image::Image;
pub use monitor::Monitor;
pub use plug::{Card, UsbDevice};

#[cfg(test)]
mod tests;
