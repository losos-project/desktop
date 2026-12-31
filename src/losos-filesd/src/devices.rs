//! The block devices that are plugged in, and what is on them.

use std::fs::File;
use std::os::unix::fs::FileExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

use losos_filesd::{parse_blkid, Lock, Volume};

use crate::unlocked::Unlocked;

/// The block devices that could hold files: not the machine's own virtio
/// disks or RAM disks, and not a disk whose partitions are listed instead,
/// or an encrypted volume that is open, in whose place is what is in it. The
/// image of a disc is one volume, whatever partitions it has for a stick.
pub fn candidates() -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir("/sys/class/block")
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if ["vd", "loop", "ram", "zram", "nbd"]
            .iter()
            .any(|p| name.starts_with(p))
        {
            continue;
        }
        let sys = entry.path();
        let has_partitions = std::fs::read_dir(&sys)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().join("partition").exists());
        let on_disc = sys.join("partition").exists() && Disc::is_on(&sys.join(".."));
        if (has_partitions && !Disc::is_on(&sys)) || on_disc || !Unlocked::is_shown(&sys) {
            continue;
        }
        // An empty card reader or a drive with no medium is 0 sectors.
        let size = std::fs::read_to_string(sys.join("size")).unwrap_or_default();
        if size.trim() == "0" {
            continue;
        }
        out.push(name);
    }
    out.sort();
    out
}

/// A disc, or the image of one.
struct Disc;

impl Disc {
    /// Whether one is on the disk at `sys`: it can only be read, and starts
    /// as ISO 9660 or UDF does.
    fn is_on(sys: &Path) -> bool {
        let mut start = [0; 5];
        std::fs::read_to_string(sys.join("ro")).is_ok_and(|ro| ro.trim() == "1")
            && std::fs::canonicalize(sys)
                .and_then(|sys| {
                    File::open(Path::new("/dev").join(sys.file_name().unwrap_or_default()))
                })
                .and_then(|disk| disk.read_exact_at(&mut start, 0x8001))
                .is_ok_and(|()| [*b"CD001", *b"BEA01"].contains(&start))
    }
}

pub fn size_of(device: &str) -> u64 {
    std::fs::read_to_string(format!("/sys/class/block/{device}/size"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map_or(0, |sectors| sectors * 512)
}

pub fn probe(device: &str) -> Option<Volume> {
    let node = format!("/dev/{device}");
    if File::open(&node).is_ok_and(|mut volume| Lock::is_bitlocker(&mut volume).unwrap_or(false)) {
        return Some(Volume {
            device: device.to_owned(),
            label: String::new(),
            uuid: String::new(),
            fstype: Lock::BitLocker.fstype().to_owned(),
        });
    }
    let out = Command::new("blkid")
        .arg(node)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    parse_blkid(String::from_utf8_lossy(&out.stdout).lines().next()?)
}
