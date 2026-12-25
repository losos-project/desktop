//! The block devices that are plugged in, and what is on them.

use std::process::{Command, Stdio};

use losos_filesd::{parse_blkid, Volume};

/// The block devices that could hold files: not the machine's own virtio
/// disks or RAM disks, and not a disk whose partitions are listed instead.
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
        if has_partitions {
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

pub fn size_of(device: &str) -> u64 {
    std::fs::read_to_string(format!("/sys/class/block/{device}/size"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map_or(0, |sectors| sectors * 512)
}

pub fn probe(device: &str) -> Option<Volume> {
    let out = Command::new("blkid")
        .arg(format!("/dev/{device}"))
        .stdin(Stdio::null())
        .output()
        .ok()?;
    parse_blkid(String::from_utf8_lossy(&out.stdout).lines().next()?)
}
