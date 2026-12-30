//! A drive of the PC's own that could be opened.

use std::fmt;
use std::path::Path;

use miette::{miette, Result};

use crate::Blocks;

/// A partition, a disk without any, or a disc, with files on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    device: String,
    label: String,
    fstype: String,
    size: u64,
    read_only: bool,
    /// Its logical and physical sectors, which its filesystem may rely on.
    sectors: (u32, u32),
}

impl Drive {
    /// Every drive that could be opened now.
    ///
    /// # Errors
    /// `lsblk` does not say what there is.
    pub fn all() -> Result<Vec<Self>> {
        Ok(Blocks::now()?.drives(Path::new("/sys")))
    }

    /// The one on `device`, which is a name under `/dev`.
    ///
    /// # Errors
    /// There is none, it is in use, or it is the system's.
    pub fn on(device: &str) -> Result<Self> {
        Self::all()?
            .into_iter()
            .find(|drive| drive.device == device)
            .ok_or_else(|| miette!("{device} is no drive that can be opened"))
    }

    /// The one on `device` with a filesystem `fstype` of `size` bytes.
    pub(crate) fn new(device: &str, label: &str, fstype: &str, size: u64) -> Self {
        Self {
            device: device.to_owned(),
            label: label.to_owned(),
            fstype: fstype.to_owned(),
            size,
            read_only: false,
            sectors: (512, 512),
        }
    }

    /// The same, as hardware that has `sectors` and may only be read.
    pub(crate) fn with(self, sectors: (u32, u32), read_only: bool) -> Self {
        Self {
            read_only,
            sectors,
            ..self
        }
    }

    /// Whether it can only be read.
    pub(crate) fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Its logical and its physical sectors' size.
    pub(crate) fn sectors(&self) -> (u32, u32) {
        self.sectors
    }

    /// Its device's name under `/dev`.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// What a person calls it: its label, or its size without one.
    #[must_use]
    pub fn name(&self) -> String {
        let label: String = self.label.chars().filter(|c| !c.is_control()).collect();
        match label.trim() {
            "" => format!("{} drive", self.shown_size()),
            label => label.to_owned(),
        }
    }

    /// Its size as drives are sold, in powers of a thousand.
    fn shown_size(&self) -> String {
        let units = [("TB", 1_000_000_000_000), ("GB", 1_000_000_000)];
        let (unit, bytes) = units
            .into_iter()
            .find(|(_, bytes)| self.size >= *bytes)
            .unwrap_or(("MB", 1_000_000));
        let tenths = (self.size * 10 + bytes / 2) / bytes;
        if tenths < 100 && !tenths.is_multiple_of(10) {
            format!("{}.{} {unit}", tenths / 10, tenths % 10)
        } else {
            format!("{} {unit}", (tenths + 5) / 10)
        }
    }
}

/// A line of `losos-files drives`: device, name, filesystem and size in
/// bytes, tab-separated.
impl fmt::Display for Drive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            device,
            fstype,
            size,
            ..
        } = self;
        write!(f, "{device}\t{}\t{fstype}\t{size}", self.name())
    }
}
