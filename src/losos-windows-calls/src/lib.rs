//! Windows as `LosOS`'s installer for Windows needs it: a disk's partition
//! table, a drive's place on its disk, the firmware's variables, what the
//! machine is, a few registry values, and starting again as administrator.
//! The installer decides; nothing here chooses. On another system the crate
//! is empty.
#![cfg(windows)]

mod administrator;
mod buffer;
mod call;
mod device;
mod drive;
mod firmware;
mod gpt;
mod registry;
mod system;
mod volume;

pub use administrator::Administrator;
pub use drive::{Geometry, PhysicalDrive};
pub use firmware::Firmware;
pub use gpt::{GptHeader, Partition};
pub use registry::LocalMachine;
pub use system::{Processor, System};
pub use volume::{Extent, Extents, Volume};
pub use windows_sys::core::GUID;
