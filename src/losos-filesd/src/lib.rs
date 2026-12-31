//! losos-filesd, the files machine's init and its one daemon
//! (docs/files-machine.md): it mounts the storage the machine is given (USB
//! sticks and disks over USB/IP, SD cards in a reader handed through) and
//! serves each to the host, which shows them in Files. The filesystems'
//! code, which parses whatever is on a stranger's stick, runs here, in a
//! machine with no network and nothing the host trusts.
//!
//! The pieces that are pure text, and tested as such, are here.

mod config;
pub mod fstab;
mod list;
mod lock;
mod share;
mod volume;

pub use config::Config;
pub use list::VolumeList;
pub use lock::Lock;
pub use share::{parse_url, Share};
pub use volume::{mount_name, mount_options, parse_blkid, valid_name, Volume};

/// Where each volume is mounted, by its name.
pub const MEDIA: &str = "/media";
/// The volumes, as `losos-filesd list` prints them, kept by the daemon.
pub const VOLUMES: &str = "/run/losos-filesd/volumes";
/// Devices ejected while still plugged in, which the daemon leaves alone.
pub const EJECTED: &str = "/run/losos-filesd/ejected";
