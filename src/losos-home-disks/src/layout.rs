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
    /// disk.nix's weights: a fifth of what is left for root, the rest home's.
    const ROOT: u64 = 250;
    const BOTH: u64 = 1250;
    /// Root never takes more than this, so `/home` keeps some of the disk.
    const ROOT_MOST: u64 = 1000;

    /// The disks that belong to this one, by the kernel's names.
    #[must_use]
    pub fn others(self) -> Vec<String> {
        let mut disks: Vec<String> = self
            .blocks
            .joined(self.disk)
            .into_iter()
            .map(|p| p.disk)
            .collect();
        disks.dedup();
        disks
    }

    /// Writes the drop-ins for a `/home` over `others` as well into
    /// `definitions`, beside whatever is there. For none it writes nothing.
    ///
    /// # Errors
    /// When a file cannot be written.
    pub fn write(self, others: &[String], definitions: &Path) -> io::Result<()> {
        if others.is_empty() {
            return Ok(());
        }
        let size = others.iter().map(|d| self.blocks.size(d)).sum();
        let root = Self::root_weight(self.blocks.size(self.disk), size);
        let home = Self::BOTH - root;
        let label = format!("{}{}", Self::HOME, others.len());
        Self::drop_in(definitions, "30-root", &format!("Weight={root}\n"))?;
        // systemd-growfs fails on a file system over several disks, and this
        // one fills its partitions already.
        let settings = format!("Label={label}\nFormat=btrfs\nGrowFileSystem=no\nWeight={home}\n");
        Self::drop_in(definitions, "40-home", &settings)
    }

    /// Waits up to `patience` for as many disks as `/home`'s label names. A
    /// hard disk spins up long after the solid-state one the system starts
    /// from, and a factory reset that missed it would leave it out for good.
    pub fn wait(self, patience: Duration) {
        let start = Instant::now();
        while self.blocks.joined(self.disk).len() < self.expected() && start.elapsed() < patience {
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn expected(self) -> usize {
        self.blocks
            .partitions()
            .iter()
            .filter(|p| p.disk == self.disk)
            .find_map(|p| p.label.strip_prefix(Self::HOME)?.parse().ok())
            .unwrap_or_default()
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
        let dir: PathBuf = definitions.join(format!("{definition}.conf.d"));
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("losos-home-disks.conf"),
            format!("[Partition]\n{settings}"),
        )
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
