//! What systemd-repart has to do differently on the system disk when other
//! disks belong to it: `/home` as btrfs, which can span them, and a larger
//! share for root, since `/home` has the others.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use crate::Blocks;

/// The drop-ins for the disk the system is on.
#[derive(Debug, Clone, Copy)]
pub struct Layout<'a> {
    pub blocks: &'a Blocks,
    /// The system disk, by the kernel's name.
    pub disk: &'a str,
}

impl Layout<'_> {
    /// What `/home`'s label starts with when it spans disks; the number of
    /// disks beside the system's follows.
    pub const HOME: &'static str = "losos-home+";
    /// And its label, repart's own, when it is on one disk.
    const HOME_ALONE: &'static str = "home";
    /// disk.nix's name for `/home`.
    const HOME_DEFINITION: &'static str = "40-home";
    /// disk.nix's weights: a fifth of what is left for root, the rest home's.
    const ROOT: u64 = 250;
    const BOTH: u64 = 1250;
    /// Root never takes more than this, so `/home` keeps some of the disk.
    const ROOT_MOST: u64 = 1000;

    /// The disks that belong to this one, by the kernel's names.
    ///
    /// # Errors
    /// When more disks say so than `/home`'s label counts. Anyone can write a
    /// label, and nothing tells which of them are the system's own.
    pub fn others(self) -> Result<Vec<String>, String> {
        let joined = self.blocks.joined(self.disk);
        match self.expected() {
            Some(expected) if joined.len() > expected => Err(format!(
                "/home has {expected} disks beside {}, and {} are labelled as its own: using none of them",
                self.disk,
                joined.len()
            )),
            _ => Ok(joined.into_iter().map(|p| p.disk).collect()),
        }
    }

    /// Writes the drop-ins for a `/home` over `others` as well into
    /// `definitions`, beside whatever is there; none for a system of one disk.
    /// The label keeps the number it had, so a disk that is not there for a
    /// factory reset can join once it is back.
    ///
    /// # Errors
    /// When a file cannot be written.
    pub fn write(self, others: &[String], definitions: &Path) -> io::Result<()> {
        let count = self.expected().unwrap_or(others.len());
        if count == 0 {
            return Ok(());
        }
        let size = others.iter().map(|d| self.blocks.size(d)).sum();
        let root = Self::root_weight(self.blocks.size(self.disk), size);
        let home = Self::BOTH - root;
        let label = format!("{}{count}", Self::HOME);
        Self::drop_in(definitions, "30-root", &format!("Weight={root}\n"))?;
        Self::drop_in(
            definitions,
            Self::HOME_DEFINITION,
            &format!("Label={label}\nFormat=btrfs\nWeight={home}\n"),
        )
    }

    /// How many other disks [`Layout::write`] counted on in `definitions`,
    /// none if it wrote nothing there.
    #[must_use]
    pub fn planned(definitions: &Path) -> usize {
        fs::read_to_string(Self::file(definitions, Self::HOME_DEFINITION))
            .unwrap_or_default()
            .lines()
            .find_map(|line| Self::count(line.strip_prefix("Label=")?))
            .unwrap_or_default()
    }

    /// Waits up to `patience` for as many disks as `/home`'s label names. A
    /// hard disk spins up long after the solid-state one the system starts
    /// from, and a factory reset that missed it would make `/home` without it.
    pub fn wait(self, patience: Duration) {
        let start = Instant::now();
        while self.blocks.joined(self.disk).len() < self.expected().unwrap_or_default()
            && start.elapsed() < patience
        {
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// How many other disks `/home`'s label counts, `None` when there is no
    /// `/home`: before the first boot, or after a reset that was cut short.
    fn expected(self) -> Option<usize> {
        self.blocks
            .partitions()
            .iter()
            .filter(|p| p.disk == self.disk)
            .find_map(|p| match p.label.as_str() {
                Self::HOME_ALONE => Some(0),
                label => Self::count(label),
            })
    }

    fn count(label: &str) -> Option<usize> {
        label.strip_prefix(Self::HOME)?.parse().ok()
    }

    /// Root's weight for the same share of all the disks it would have of
    /// one: a fifth, as far as the system disk has it.
    fn root_weight(system: u64, others: u64) -> u64 {
        let share = u128::from(Self::ROOT) * (u128::from(system) + u128::from(others));
        u64::try_from(share / u128::from(system.max(1)))
            .unwrap_or(u64::MAX)
            .min(Self::ROOT_MOST)
    }

    fn drop_in(definitions: &Path, definition: &str, settings: &str) -> io::Result<()> {
        let file = Self::file(definitions, definition);
        file.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::write(file, format!("[Partition]\n{settings}"))
    }

    fn file(definitions: &Path, definition: &str) -> PathBuf {
        definitions.join(format!("{definition}.conf.d/losos-home-disks.conf"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_gets_its_fifth_of_all_the_disks() {
        assert_eq!(Layout::root_weight(100, 0), 250);
        assert_eq!(Layout::root_weight(100, 100), 500);
        // A small system disk beside a large one keeps some room for /home.
        assert_eq!(Layout::root_weight(100, 4000), 1000);
    }
}
