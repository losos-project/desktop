//! Disks and partitions, as the kernel lists them in sysfs. That needs no
//! udev, so it is as true in the initrd as it is later. The kernel knows the
//! labels and UUIDs of partitions it read off the disk itself, not of those
//! repart has added since the PC started.
use std::fs;
use std::path::{Path, PathBuf};

/// A partition and what its table says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    /// The kernel's name for it, such as `sda1`.
    pub name: String,
    /// The disk it is on, such as `sda`.
    pub disk: String,
    /// Its GPT label, empty without one.
    pub label: String,
    /// Its GPT UUID, empty without one.
    pub uuid: String,
}

/// The block devices under a sysfs tree.
#[derive(Debug, Clone)]
pub struct Blocks {
    class: PathBuf,
}

impl Blocks {
    /// What every label of a disk joined to `/home` starts with.
    const TAG: &'static str = "losos-home-";
    /// How much of the ESP's UUID follows it: a GPT label holds 36
    /// characters, and the UUID's first four groups are 23.
    const TAG_UUID: usize = 23;
    /// The label repart gives an ESP.
    const ESP: &'static str = "esp";

    /// The devices of the sysfs mounted at `sys`.
    #[must_use]
    pub fn new(sys: &Path) -> Self {
        Self {
            class: sys.join("class/block"),
        }
    }

    /// The disk under `node`: a disk, a partition, or a mapping (verity,
    /// LUKS) over either.
    #[must_use]
    pub fn disk_of(&self, node: &Path) -> Option<String> {
        let node = fs::canonicalize(node).unwrap_or_else(|_| node.to_path_buf());
        self.disk_under(node.file_name()?.to_str()?)
    }

    fn disk_under(&self, name: &str) -> Option<String> {
        let dir = fs::canonicalize(self.class.join(name)).ok()?;
        if dir.join("partition").exists() {
            return Some(dir.parent()?.file_name()?.to_str()?.to_owned());
        }
        let below = Self::names(&dir.join("slaves")).into_iter().next();
        match below {
            Some(below) => self.disk_under(&below),
            None => Some(name.to_owned()),
        }
    }

    /// A disk's size in bytes. sysfs counts in 512-byte sectors whatever the
    /// disk's own are.
    #[must_use]
    pub fn size(&self, disk: &str) -> u64 {
        fs::read_to_string(self.class.join(disk).join("size"))
            .ok()
            .and_then(|sectors| sectors.trim().parse::<u64>().ok())
            .unwrap_or_default()
            * 512
    }

    /// What a disk calls itself, empty if it does not say.
    #[must_use]
    pub fn model(&self, disk: &str) -> String {
        fs::read_to_string(self.class.join(disk).join("device/model"))
            .map(|model| model.trim().to_owned())
            .unwrap_or_default()
    }

    /// Every partition of every disk.
    #[must_use]
    pub fn partitions(&self) -> Vec<Partition> {
        Self::names(&self.class)
            .into_iter()
            .filter(|name| self.class.join(name).join("partition").exists())
            .filter_map(|name| self.partition(name))
            .collect()
    }

    fn partition(&self, name: String) -> Option<Partition> {
        let uevent = fs::read_to_string(self.class.join(&name).join("uevent")).ok()?;
        let value = |key: &str| {
            uevent
                .lines()
                .find_map(|line| line.strip_prefix(key))
                .unwrap_or_default()
                .to_owned()
        };
        Some(Partition {
            disk: self.disk_under(&name)?,
            label: value("PARTNAME="),
            uuid: value("PARTUUID=").to_ascii_lowercase(),
            name,
        })
    }

    /// The label of the partitions that belong with the one of UUID `esp`.
    #[must_use]
    pub fn tag(esp: &str) -> Option<String> {
        let start = esp.get(..Self::TAG_UUID)?.to_ascii_lowercase();
        Some(format!("{}{start}", Self::TAG))
    }

    /// The partitions on other disks labelled as the system's on `disk`. Only
    /// its ESP's UUID counts: those of `/usr` come from its verity hash, so
    /// they are the same on every PC and in every release's file names.
    #[must_use]
    pub fn joined(&self, disk: &str) -> Vec<Partition> {
        let (own, others): (Vec<_>, Vec<_>) =
            self.partitions().into_iter().partition(|p| p.disk == disk);
        let tags: Vec<String> = own
            .iter()
            .filter(|p| p.label == Self::ESP)
            .filter_map(|p| Self::tag(&p.uuid))
            .collect();
        others
            .into_iter()
            .filter(|p| tags.contains(&p.label))
            .collect()
    }

    /// The names in a directory, sorted; none if it cannot be read.
    pub(crate) fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    }
}
