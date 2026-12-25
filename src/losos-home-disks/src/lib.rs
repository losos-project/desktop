//! One `/home` across several disks (docs/layout.md).
//!
//! The system itself (the ESP, both `/usr` slots, root and swap) stays on one
//! disk, where the firmware, sysupdate and systemd-gpt-auto-generator look
//! for it. Every other disk holds one partition, and `/home` is a btrfs
//! filesystem over its own partition and those. A label ties each of them to
//! the system disk ([`Blocks::tag`]), so nothing but the disks has to
//! remember which belong together, not even across a factory reset.
#![forbid(unsafe_code)]

mod absent;
mod blocks;
mod home;
mod layout;
mod mounts;

pub use absent::Absent;
pub use blocks::{Blocks, Partition};
pub use home::Home;
pub use layout::Layout;
pub use mounts::Mounts;
