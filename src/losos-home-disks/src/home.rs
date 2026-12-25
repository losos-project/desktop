//! The mounted `/home` and the disks it does not have yet.
use std::path::{Path, PathBuf};

use crate::Blocks;

/// The btrfs `/home` of the system on one disk.
#[derive(Debug, Clone)]
pub struct Home<'a> {
    blocks: &'a Blocks,
    /// Where the kernel lists mounted btrfs filesystems and their devices.
    btrfs: PathBuf,
}

impl<'a> Home<'a> {
    /// `/home` among `blocks`, in the sysfs mounted at `sys`.
    #[must_use]
    pub fn new(blocks: &'a Blocks, sys: &Path) -> Self {
        Self {
            blocks,
            btrfs: sys.join("fs/btrfs"),
        }
    }

    /// The nodes that belong to the system on `disk` and are not in its
    /// `/home`, which has to be mounted and is made for `planned` of them.
    ///
    /// # Errors
    /// When there are more than it is made for, or no btrfs on `disk` is
    /// mounted to take them.
    pub fn missing(&self, disk: &str, planned: usize) -> Result<Vec<PathBuf>, String> {
        let joined = self.blocks.joined(disk);
        if joined.is_empty() || planned == 0 {
            return Ok(Vec::new());
        }
        let own: Vec<String> = self
            .blocks
            .partitions()
            .into_iter()
            .filter(|p| p.disk == disk)
            .map(|p| p.name)
            .collect();
        let devices = Blocks::names(&self.btrfs)
            .into_iter()
            .map(|id| Blocks::names(&self.btrfs.join(id).join("devices")))
            .find(|devices| devices.iter().any(|d| own.contains(d)))
            .ok_or_else(|| format!("/home on {disk} is not a mounted btrfs filesystem"))?;
        if devices.len() > planned {
            return Ok(Vec::new());
        }
        let missing: Vec<PathBuf> = joined
            .into_iter()
            .filter(|p| !devices.contains(&p.name))
            .map(|p| Path::new("/dev").join(p.name))
            .collect();
        if devices.len() + missing.len() > planned + 1 {
            return Err(format!(
                "more disks are labelled as part of /home than the {planned} it is made for: adding none"
            ));
        }
        Ok(missing)
    }
}
