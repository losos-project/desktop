//! The controllers the host must keep: the ones the machine cannot be used
//! without.
//!
//! The USB machine takes every USB controller it can, and with one goes
//! everything plugged into it. A controller that holds the disk the system
//! booted from, or the keyboard or pointer someone is using, stays: without
//! the first the host stops, and without the others nobody can type the
//! disk's password at the next boot or use the desktop at all. That is
//! decided once a boot, before any controller is passed through, from what
//! is plugged in then, and written as the PCI functions to keep, one per
//! line, which the passthrough unit skips with their IOMMU groups. Which of
//! the others go to the USB machine that stays on is decided then too
//! (online.rs).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::usb::pci_functions;

mod list;
mod online;

pub use list::List;
pub use online::Online;

/// Every PCI function above a mounted block device (through device-mapper,
/// to the disks under it) and above a keyboard or pointer, under `sys`.
#[must_use]
pub fn kept(sys: &Path, mountinfo: &str) -> BTreeSet<String> {
    let mut keep = BTreeSet::new();
    for path in mounted_disks(sys, mountinfo) {
        keep.extend(pci_functions(&path));
    }
    for path in input_devices(sys) {
        keep.extend(pci_functions(&path));
    }
    keep
}

/// The canonical sysfs paths of every mounted block device and the disks
/// under it, which the router also keeps the USB devices above on the host.
#[must_use]
pub fn mounted_disks(sys: &Path, mountinfo: &str) -> Vec<PathBuf> {
    mounted(mountinfo)
        .map(|dev| sys.join("dev/block").join(dev))
        .chain(btrfs(sys))
        .flat_map(|dev| disks(sys, &dev))
        .collect()
}

/// The disks of every mounted btrfs, such as a /home over several, which
/// has a number of its own in mountinfo and lists its disks here.
fn btrfs(sys: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = |dir: PathBuf| fs::read_dir(dir).into_iter().flatten().flatten();
    entries(sys.join("fs/btrfs"))
        .flat_map(move |fs| entries(fs.path().join("devices")))
        .map(|disk| disk.path())
}

/// The `major:minor` of every mounted block device in /proc/self/mountinfo.
fn mounted(mountinfo: &str) -> impl Iterator<Item = &str> {
    mountinfo
        .lines()
        .filter_map(|l| l.split_whitespace().nth(2))
        .filter(|d| !d.starts_with("0:"))
}

/// The canonical sysfs paths of a block device and everything under it:
/// the slaves of a device-mapper target such as /usr's verity, and theirs.
fn disks(sys: &Path, dev: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dev.to_path_buf()];
    while let Some(dev) = todo.pop() {
        let Ok(path) = fs::canonicalize(&dev) else {
            continue;
        };
        if out.contains(&path) || !path.starts_with(sys) {
            continue;
        }
        if let Ok(slaves) = fs::read_dir(path.join("slaves")) {
            todo.extend(slaves.flatten().map(|e| e.path()));
        }
        out.push(path);
    }
    out
}

/// The canonical sysfs paths of every input device that is a keyboard or a
/// pointer.
fn input_devices(sys: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(sys.join("class/input"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("input"))
        .filter_map(|e| fs::canonicalize(e.path()).ok())
        .filter(|path| {
            let caps = |name: &str| {
                fs::read_to_string(path.join("capabilities").join(name))
                    .map_or_default(|s| Bitmap::parse(&s))
            };
            is_keyboard(&caps("ev"), &caps("key"))
                || is_pointer(&caps("ev"), &caps("key"), &caps("rel"), &caps("abs"))
        })
}

/// A capability bitmap as sysfs prints it: hexadecimal longs, the most
/// significant first.
#[derive(Debug, Default)]
pub struct Bitmap(Vec<u64>);

impl Bitmap {
    #[must_use]
    pub fn parse(s: &str) -> Bitmap {
        Bitmap(
            s.split_whitespace()
                .rev()
                .map(|w| u64::from_str_radix(w, 16).unwrap_or(0))
                .collect(),
        )
    }

    #[must_use]
    pub fn has(&self, bit: usize) -> bool {
        self.0
            .get(bit / 64)
            .is_some_and(|w| w & (1 << (bit % 64)) != 0)
    }
}

const EV_KEY: usize = 1;
const EV_REL: usize = 2;
const EV_ABS: usize = 3;
const REL_X: usize = 0;
const REL_Y: usize = 1;
const ABS_X: usize = 0;
const ABS_Y: usize = 1;
const BTN_LEFT: usize = 0x110;
const BTN_TOOL_FINGER: usize = 0x145;
const BTN_TOUCH: usize = 0x14a;

/// udev's own test (`input_id`): Escape and the first row and a half of
/// letters, keys 1 to 31, all there.
#[must_use]
pub fn is_keyboard(ev: &Bitmap, key: &Bitmap) -> bool {
    ev.has(EV_KEY) && (1..32).all(|k| key.has(k))
}

/// A mouse (relative X and Y, a left button), or a touchpad or touch
/// screen (absolute X and Y, touch).
#[must_use]
pub fn is_pointer(ev: &Bitmap, key: &Bitmap, rel: &Bitmap, abs: &Bitmap) -> bool {
    let mouse = ev.has(EV_REL) && rel.has(REL_X) && rel.has(REL_Y) && key.has(BTN_LEFT);
    let touch = ev.has(EV_ABS)
        && abs.has(ABS_X)
        && abs.has(ABS_Y)
        && (key.has(BTN_TOUCH) || key.has(BTN_TOOL_FINGER) || key.has(BTN_LEFT));
    mouse || touch
}

#[cfg(test)]
mod tests;
