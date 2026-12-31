//! What `lsblk` says of the PC's block devices.

use std::path::Path;
use std::process::Command;

use losos_filesd::{mount_options, Lock};
use miette::{bail, IntoDiagnostic, Result, WrapErr};
use serde::Deserialize;

use crate::Drive;

/// The PC's block devices, each with what is on it.
#[derive(Debug, Deserialize)]
pub struct Blocks {
    blockdevices: Vec<Block>,
}

/// One device, and those that are on it: a disk's partitions, or what
/// device-mapper made of a partition.
#[derive(Debug, Deserialize)]
struct Block {
    kname: String,
    #[serde(rename = "type")]
    kind: String,
    size: u64,
    ro: bool,
    fstype: Option<String>,
    label: Option<String>,
    partlabel: Option<String>,
    parttype: Option<String>,
    #[serde(rename = "log-sec")]
    logical: u32,
    #[serde(rename = "phy-sec")]
    physical: u32,
    mountpoints: Vec<Option<String>>,
    #[serde(default)]
    children: Vec<Block>,
}

impl Blocks {
    /// What udev found on each device. Anyone may ask, as it reads none.
    ///
    /// # Errors
    /// `lsblk` cannot be run, or says something else than JSON.
    pub fn now() -> Result<Self> {
        let columns =
            "NAME,KNAME,TYPE,SIZE,RO,FSTYPE,LABEL,PARTLABEL,PARTTYPE,LOG-SEC,PHY-SEC,MOUNTPOINTS";
        let asked = Command::new("lsblk")
            .args(["--json", "--bytes", "--tree", "--output", columns])
            .output()
            .into_diagnostic()
            .wrap_err("cannot run lsblk")?;
        if !asked.status.success() {
            bail!("lsblk: {}", String::from_utf8_lossy(&asked.stderr).trim());
        }
        Self::read(&asked.stdout)
    }

    /// The same, from what `lsblk` printed.
    ///
    /// # Errors
    /// It is not `lsblk`'s JSON.
    pub fn read(json: &[u8]) -> Result<Self> {
        serde_json::from_slice(json)
            .into_diagnostic()
            .wrap_err("cannot read what lsblk says")
    }

    /// The drives a person could open: what holds files the machine can
    /// mount, and is neither in use nor the system's. `sys` is sysfs.
    #[must_use]
    pub fn drives(&self, sys: &Path) -> Vec<Drive> {
        self.blockdevices
            .iter()
            .flat_map(Block::volumes)
            .filter(|block| block.offered() && !block.in_btrfs(sys))
            .map(Block::drive)
            .collect()
    }
}

impl Block {
    /// Itself, and the partitions on it. Of those beside the running system,
    /// only the ones made for files: `/home` is among the others, and is not
    /// mounted yet when the PC has only just started.
    fn volumes(&self) -> impl Iterator<Item = &Self> {
        let beside_system = self.children.iter().any(Self::has_root);
        let partitions = self
            .children
            .iter()
            .filter(move |part| !beside_system || part.is_for_files());
        std::iter::once(self).chain(partitions)
    }

    /// Whether `/` is on it, or on what device-mapper made of it.
    fn has_root(&self) -> bool {
        let root = |at: &Option<String>| at.as_deref() == Some("/");
        self.mountpoints.iter().any(root) || self.children.iter().any(Self::has_root)
    }

    /// Whether its table has it as Windows' or Linux' plain files.
    fn is_for_files(&self) -> bool {
        matches!(
            self.kind_of_partition().as_str(),
            "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "0fc63daf-8483-4772-8e79-3d69d8477de4"
        )
    }

    fn kind_of_partition(&self) -> String {
        self.parttype
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    fn offered(&self) -> bool {
        let whole = matches!(self.kind.as_str(), "disk" | "part" | "rom");
        let files = self
            .fstype
            .as_deref()
            .is_some_and(|fstype| mount_options(fstype).is_some() || Lock::of(fstype).is_some());
        let used = !self.children.is_empty() || self.mountpoints.iter().any(Option::is_some);
        whole && files && !used && !self.of_a_system()
    }

    /// Whether it is there for a computer to start or run from, this one or
    /// Windows, and holds nothing of a person's.
    fn of_a_system(&self) -> bool {
        let ours = self
            .partlabel
            .as_deref()
            .is_some_and(|label| label.starts_with("losos-"));
        ours || matches!(
            self.kind_of_partition().as_str(),
            // EFI system, XBOOTLDR, Microsoft reserved, Windows recovery,
            // and the first and last of these in an MBR.
            "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
                | "bc13c2ff-59e6-4262-a352-b275fd6f7172"
                | "e3c9e316-0b5c-4db8-817d-f92df00215ae"
                | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                | "0xef"
                | "0x27"
        )
    }

    /// Whether a mounted btrfs has it, such as a `/home` over several disks,
    /// which names only one of them as its device.
    fn in_btrfs(&self, sys: &Path) -> bool {
        std::fs::read_dir(sys.join("fs/btrfs"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|one| one.path().join("devices").join(&self.kname).exists())
    }

    fn drive(&self) -> Drive {
        let label = self.label.as_deref().unwrap_or_default();
        let fstype = self.fstype.as_deref().unwrap_or_default();
        Drive::new(&self.kname, label, fstype, self.size)
            .with((self.logical, self.physical), self.ro || self.kind == "rom")
    }
}
