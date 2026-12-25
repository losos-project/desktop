//! The scratch partition on the disk being installed, which holds what was
//! fetched until sysupdate has written it into the slots.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::busy::locked;
use crate::github::File;
use crate::install::{Event, command};

/// The scratch partition's label, which says what one left behind is.
pub const SCRATCH_LABEL: &str = "losos-download";

/// How big a scratch partition must be to hold `files`: their bytes, ext4's
/// inode tables and reserved blocks, and some room on top, in whole MiB.
#[must_use]
pub fn scratch_size(files: &BTreeMap<String, File>) -> u64 {
    const MIB: u64 = 1 << 20;
    let bytes: u64 = files.values().map(|f| f.size).sum();
    (bytes + bytes / 8 + 256 * MIB).div_ceil(MIB) * MIB
}

/// A partition in the disk's free space that holds what [`super::fetch`] fetched
/// until sysupdate has written it into the slots.
#[derive(Debug)]
pub struct Scratch {
    pub node: PathBuf,
    pub number: u32,
    pub mount: PathBuf,
}

/// The partition number at the end of a node's name: 5 for /dev/vda5 and
/// /dev/nvme0n1p5.
pub fn partition_number(node: &Path) -> Option<u32> {
    let name = node.file_name()?.to_str()?;
    let digits = name.len() - name.bytes().rev().take_while(u8::is_ascii_digit).count();
    name[digits..].parse().ok()
}

impl Scratch {
    /// Adds an ext4 partition of `size` bytes to `disk` and mounts it under
    /// `work`.
    ///
    /// # Errors
    /// When repart cannot make it or it cannot be mounted.
    pub fn create(
        disk: &str,
        size: u64,
        work: &Path,
        events: &Sender<Event>,
    ) -> Result<Self, String> {
        // repart makes it from a definition of its own. It leaves the partitions
        // it has no definition for as they are, tells the kernel about the new
        // one and formats it, as it did the ESP.
        let definitions = work.join("scratch.repart.d");
        let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
        fs::create_dir_all(&definitions).map_err(|e| fail(&definitions, e))?;
        let conf = definitions.join("90-download.conf");
        fs::write(
            &conf,
            format!(
                "[Partition]\nType=linux-generic\nLabel={SCRATCH_LABEL}\nFormat=ext4\n\
                 SizeMinBytes={size}\nSizeMaxBytes={size}\n"
            ),
        )
        .map_err(|e| fail(&conf, e))?;
        let table = command(
            "systemd-repart",
            &[
                "--dry-run=no",
                &format!("--definitions={}", definitions.display()),
                "--json=short",
                disk,
            ],
            true,
            events,
        )?;
        let node = scratch_node(&table)?;
        let number = partition_number(&node)
            .ok_or_else(|| format!("{}: no partition number", node.display()))?;
        command("udevadm", &["settle"], false, events)?;
        let mount = work.join("download");
        fs::create_dir_all(&mount).map_err(|e| fail(&mount, e))?;
        command(
            "mount",
            &[
                "-t",
                "ext4",
                &node.to_string_lossy(),
                &mount.to_string_lossy(),
            ],
            false,
            events,
        )?;
        Ok(Scratch {
            node,
            number,
            mount,
        })
    }

    /// Unmounts the partition and takes it off `disk` again.
    ///
    /// # Errors
    /// When a tool fails, which leaves the partition there.
    pub fn remove(self, disk: &str, events: &Sender<Event>) -> Result<(), String> {
        command("umount", &[&self.mount.to_string_lossy()], false, events)?;
        let node = self.node.to_string_lossy();
        // So nothing later mistakes the space for a filesystem.
        command("wipefs", &["--all", &node], false, events)?;
        // The ESP is still mounted, so the kernel will not reread the whole
        // table; sfdisk only writes it, and partx drops the one partition.
        let number = self.number.to_string();
        command(
            "sfdisk",
            &["--no-reread", "--no-tell-kernel", "--delete", disk, &number],
            false,
            events,
        )?;
        let partx = ["partx", "--delete", "--nr", &number, disk];
        locked(disk, &partx, events)?;
        command("udevadm", &["settle"], false, events)?;
        Ok(())
    }
}

/// The scratch partition's node, from repart's JSON summary of the table.
///
/// # Errors
/// When it is not JSON, or has no scratch partition.
pub fn scratch_node(json: &str) -> Result<PathBuf, String> {
    let table: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("systemd-repart's output: {e}"))?;
    table
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["label"] == SCRATCH_LABEL)
        .and_then(|p| p["node"].as_str())
        .map(PathBuf::from)
        .ok_or_else(|| "systemd-repart reported no scratch partition".to_owned())
}
