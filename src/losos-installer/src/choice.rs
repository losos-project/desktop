//! The disks picked for one install, and which of them the system goes on.
use std::path::{Path, PathBuf};

use crate::disks::Disk;
use crate::layout::Layout;
use crate::serve::Config;
use crate::smallest::Smallest;
use crate::stateless::medium::{MANIFEST, Medium};

#[cfg(test)]
mod tests;

/// The disks of one install, all of them to be erased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The one the PC starts from. It holds everything but the part of
    /// `/home` that is on the others.
    pub system: Disk,
    /// The others.
    pub more: Vec<Disk>,
}

impl Choice {
    /// Whether an install can take several disks: the medium makes `/home`
    /// itself, or carries LosOS's layout for more than one drive.
    #[must_use]
    pub fn several(config: &Config) -> bool {
        match Medium::read(Path::new(MANIFEST)) {
            Some(medium) => medium.is_ok_and(|m| m.disko.iter().any(|s| s.drives > 1)),
            None => config.encryption.is_some(),
        }
    }

    /// The disks at `picked`, which have to be among those `offered`: never
    /// the medium, never a partition. One that is not what was `listed` under
    /// its name is refused: `/dev/sdb` can be another disk by now.
    ///
    /// # Errors
    /// Says, for the page, what is wrong with the pick.
    pub fn of(
        picked: &[PathBuf],
        listed: &[Disk],
        offered: Vec<Disk>,
        config: &Config,
    ) -> Result<Self, String> {
        if let Some(unknown) = picked
            .iter()
            .find(|path| !offered.iter().any(|d| d.path == **path))
        {
            return Err(format!(
                "{} is not a disk that can be installed onto.",
                unknown.display()
            ));
        }
        let disks: Vec<Disk> = offered
            .into_iter()
            .filter(|d| picked.contains(&d.path))
            .collect();
        disks
            .iter()
            .find(|d| d.replaces_one_of(listed))
            .map_or(Ok(()), |other| Err(Self::changed(other)))?;
        if disks.len() > 1 && !Self::several(config) {
            return Err("This installer puts the system on one disk only.".into());
        }
        // LosOS's layout has its own sizes, which disko checks.
        let smallest = if Path::new(MANIFEST).exists() {
            Smallest::default()
        } else {
            Smallest::of(config)
        };
        Self::fit(disks, smallest)
    }

    /// Puts the system on the disk that suits it best, of those with room
    /// for it: built in rather than on a cable, solid-state rather than
    /// spinning, and then the largest.
    ///
    /// # Errors
    /// When the system fits on none of them, or one is too small for a share
    /// of `/home`.
    pub fn fit(mut disks: Vec<Disk>, smallest: Smallest) -> Result<Self, String> {
        if disks.len() > 1 {
            disks.iter().try_for_each(Smallest::beside)?;
        }
        let best = (0..disks.len())
            .rev()
            .filter(|i| smallest.check(&disks[*i]).is_ok())
            .max_by_key(|i| {
                let disk = &disks[*i];
                (!disk.removable, !disk.rotational, disk.size)
            });
        match (best, disks.as_slice()) {
            (Some(best), _) => Ok(Self {
                system: disks.remove(best),
                more: disks,
            }),
            (None, [only]) => Err(smallest.check(only).err().unwrap_or_default()),
            (None, _) => Err(smallest.none_fits()),
        }
    }

    /// Checks in the sysfs at `sys` that each is still the disk that was
    /// picked: getting ready to erase them can take minutes.
    ///
    /// # Errors
    /// Names one that is not.
    pub fn unchanged(&self, sys: &Path) -> Result<(), String> {
        self.disks()
            .find(|disk| Disk::seq_at(&sys.join("class/block").join(&disk.name)) != disk.seq)
            .map_or(Ok(()), |other| Err(Self::changed(other)))
    }

    fn changed(disk: &Disk) -> String {
        format!(
            "{} is not the disk it was in the list. Go back and pick again.",
            disk.path.display()
        )
    }

    /// `layout` for these disks.
    #[must_use]
    pub fn layout(&self, layout: &Layout) -> Layout {
        let names = self.more.iter().map(|d| d.path.to_string_lossy());
        Layout {
            beside: names.map(|n| Layout::name(&n).to_owned()).collect(),
            ..layout.clone()
        }
    }

    fn disks(&self) -> impl Iterator<Item = &Disk> {
        std::iter::once(&self.system).chain(&self.more)
    }

    /// Every disk's node, the system's first.
    #[must_use]
    pub fn nodes(&self) -> Vec<PathBuf> {
        self.disks().map(|d| d.path.clone()).collect()
    }

    /// How a report names them.
    #[must_use]
    pub fn describe(&self) -> String {
        let names: Vec<String> = self.disks().map(Disk::describe).collect();
        names.join(" + ")
    }
}
