//! The smallest disk the OS fits on.
//!
//! Read from the same repart definitions that lay the disk out, so it cannot
//! drift from them. Without this check a small disk took a whole install and
//! only failed at its first boot, which had no room for root and `/home`.
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::disks::Disk;
use crate::serve::Config;

/// Room for the partition table at both ends and for aligning partitions.
const TABLE: u64 = 16 << 20;

/// The least bytes a disk must have.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Smallest(u64);

impl Smallest {
    /// For the disk `config` lays out: the installer's partitions and the
    /// ones first boot adds. Swap is not among them, as it gives way.
    #[must_use]
    pub fn of(config: &Config) -> Self {
        let root = config.encryption.as_ref().map(|l| l.definitions.as_path());
        Self::read([Some(config.repart_definitions.as_path()), root])
    }

    /// The sum over the partitions in `folders`. One that is in both, by its
    /// file's name, counts once, at its larger size.
    pub fn read<'a>(folders: impl IntoIterator<Item = Option<&'a Path>>) -> Self {
        let mut sizes = BTreeMap::new();
        for entry in folders
            .into_iter()
            .flatten()
            .filter_map(|folder| fs::read_dir(folder).ok())
            .flatten()
            .flatten()
        {
            // The drop-in folders beside the definitions do not read as files.
            if let Ok(text) = fs::read_to_string(entry.path()) {
                let size = sizes.entry(entry.file_name()).or_default();
                *size = Self::minimum(&text).max(*size);
            }
        }
        Self(sizes.values().sum::<u64>() + TABLE)
    }

    /// A definition's `SizeMinBytes=`, or 0 without one.
    fn minimum(definition: &str) -> u64 {
        definition
            .lines()
            .find_map(|line| line.trim().strip_prefix("SizeMinBytes="))
            .and_then(Self::bytes)
            .unwrap_or_default()
    }

    /// A size as repart writes it: a number with an optional K, M, G or T,
    /// each 1024 of the one before.
    fn bytes(size: &str) -> Option<u64> {
        let digits = size.trim_end_matches(['K', 'M', 'G', 'T']);
        let shift = match &size[digits.len()..] {
            "" => 0,
            "K" => 10,
            "M" => 20,
            "G" => 30,
            "T" => 40,
            _ => return None,
        };
        digits.parse::<u64>().ok()?.checked_mul(1 << shift)
    }

    /// The need in the units disks are sold in, as the disk list shows them,
    /// rounded up, so it never reads as what a disk already has.
    fn gigabytes(self) -> u64 {
        self.0.div_ceil(1_000_000_000)
    }

    /// What to say when several disks were picked and none has the room.
    #[must_use]
    pub fn none_fits(self) -> String {
        format!(
            "One of the disks has to be at least {} GB, because the system itself has to fit on one. The others can be any size.",
            self.gigabytes()
        )
    }

    /// Whether `disk` can take a share of `/home`. A card reader's or a board's
    /// few megabytes cannot: repart fits no partition on them.
    ///
    /// # Errors
    /// Says, for the page, that it is too small.
    pub fn beside(disk: &Disk) -> Result<(), String> {
        if disk.size >= TABLE {
            return Ok(());
        }
        Err(format!(
            "{} is too small to be of use. Leave it out.",
            disk.describe()
        ))
    }

    /// Whether the OS fits on `disk`.
    ///
    /// # Errors
    /// Says, for the page, how large a disk the OS needs.
    pub fn check(self, disk: &Disk) -> Result<(), String> {
        if disk.size >= self.0 {
            return Ok(());
        }
        Err(format!(
            "{} is too small. This system needs a disk of at least {} GB.",
            disk.describe(),
            self.gigabytes()
        ))
    }
}

#[cfg(test)]
impl Smallest {
    /// A need of `bytes`.
    pub(crate) fn bytes_of(bytes: u64) -> Self {
        Self(bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const GIB: u64 = 1 << 30;

    fn disk(size: u64) -> Disk {
        Disk {
            name: "vda".into(),
            path: PathBuf::from("/dev/vda"),
            size,
            model: String::new(),
            removable: false,
            rotational: false,
            seq: 0,
        }
    }

    #[test]
    fn sizes_are_read_as_repart_writes_them() {
        assert_eq!(Smallest::bytes("256M"), Some(256 << 20));
        assert_eq!(Smallest::bytes("16G"), Some(16 * GIB));
        assert_eq!(Smallest::bytes("4096"), Some(4096));
        assert_eq!(Smallest::bytes("1GM"), None);
        assert_eq!(Smallest::bytes("G"), None);
        assert_eq!(Smallest::minimum("[Partition]\nType=esp\n"), 0);
    }

    #[test]
    fn a_partition_in_both_folders_counts_once() {
        let dir = std::env::temp_dir().join(format!("losos-smallest-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (medium, root) = (dir.join("medium"), dir.join("root"));
        fs::create_dir_all(&medium).unwrap();
        fs::create_dir_all(root.join("30-root.conf.d")).unwrap();
        let write = |path: PathBuf, size: &str| {
            fs::write(path, format!("[Partition]\nSizeMinBytes={size}\n")).unwrap();
        };
        write(medium.join("10-esp.conf"), "512M");
        write(medium.join("21-usr-a.conf"), "16G");
        fs::write(root.join("10-esp.conf"), "[Partition]\nType=esp\n").unwrap();
        write(root.join("21-usr-a.conf"), "16G");
        write(root.join("30-root.conf"), "8G");

        let smallest = Smallest::read([Some(medium.as_path()), None, Some(root.as_path())]);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(smallest, Smallest(24 * GIB + GIB / 2 + TABLE));

        assert_eq!(smallest.check(&disk(32 * GIB)), Ok(()));
        assert_eq!(
            smallest.check(&disk(20 * GIB)).unwrap_err(),
            "vda, 21.5 GB is too small. This system needs a disk of at least 27 GB."
        );
    }
}
