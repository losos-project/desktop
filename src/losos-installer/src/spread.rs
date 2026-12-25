//! `/home` over every disk picked, the system on one of them
//! (docs/installer.md, "Installing onto several disks").
//!
//! Each of the other disks gets one partition, labelled as the system disk's
//! (losos-home-disks). Root, /home and swap are then made here rather than
//! by the first boot, /home as btrfs, and the partitions are added to it
//! before anyone has a file there.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use losos_home_disks::Blocks;

use crate::busy::{self, forget_partitions};
use crate::choice::Choice;
use crate::encrypt::Layout;
use crate::install::{Event, command};
use crate::serve::Config;

/// The disks beside the system's.
#[derive(Debug, Clone)]
pub struct Spread {
    /// What root, /home and swap are made from.
    layout: Layout,
    more: Vec<PathBuf>,
}

impl Spread {
    /// The GPT type of `/home`.
    const HOME: &'static str = "933ac7e1-2eb4-4f13-b844-0e14e2aef915";

    /// The spread `choice` asks for, `None` for a single disk.
    pub fn over(config: &Config, choice: &Choice) -> Option<Self> {
        let layout = choice.layout(config.encryption.as_ref()?);
        let more: Vec<PathBuf> = choice.more.iter().map(|d| d.path.clone()).collect();
        (!more.is_empty()).then_some(Self { layout, more })
    }

    /// The label that ties a disk to the system disk repart just wrote
    /// `table` on.
    pub fn label(table: &str) -> Result<String, String> {
        let table: serde_json::Value =
            serde_json::from_str(table).map_err(|e| format!("systemd-repart's output: {e}"))?;
        table
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["type"] == "esp")
            .and_then(|p| Blocks::tag(p["uuid"].as_str()?))
            .ok_or_else(|| "systemd-repart gave the ESP no UUID".to_owned())
    }

    /// Checks that nothing uses the other disks, before any is erased.
    pub(crate) fn let_go(&self, events: &Sender<Event>) -> Result<(), String> {
        self.more
            .iter()
            .try_for_each(|disk| busy::let_go(&disk.to_string_lossy(), events))
    }

    /// Erases the other disks and gives each its partition.
    pub(crate) fn erase(
        &self,
        table: &str,
        work: &Path,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        let dir = work.join("spread.repart.d");
        let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
        fs::create_dir_all(&dir).map_err(failed)?;
        let label = Self::label(table)?;
        let definition = format!("[Partition]\nType=linux-generic\nLabel={label}\n");
        fs::write(dir.join("10-home.conf"), definition).map_err(failed)?;
        let definitions = format!("--definitions={}", dir.display());
        for disk in &self.more {
            let disk = disk.to_string_lossy();
            forget_partitions(&disk, events)?;
            let args = [
                "--dry-run=no",
                "--empty=force",
                "--seed=random",
                &definitions,
                &disk,
            ];
            command("systemd-repart", &args, false, events).map_err(|e| format!("{disk}: {e}"))?;
        }
        Ok(())
    }

    /// Makes root, /home and swap on `disk`, where `make` says they are not
    /// there yet, and adds the other disks to /home. `table` is the one the
    /// others were labelled after: the download took a while, and a disk
    /// unplugged since can have left its name to another.
    pub(crate) fn join(
        &self,
        disk: &str,
        table: &str,
        work: &Path,
        make: bool,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        if make {
            self.layout.make(disk, work, true, events)?;
        }
        command("udevadm", &["settle"], false, events)?;
        let home = Self::partition(disk, "PARTTYPE", Self::HOME, events)?;
        let label = Self::label(table)?;
        let mut args = vec!["device".to_owned(), "add".into(), "--force".into()];
        for disk in &self.more {
            args.push(Self::partition(
                &disk.to_string_lossy(),
                "PARTLABEL",
                &label,
                events,
            )?);
        }
        let mount = work.join("home");
        fs::create_dir_all(&mount).map_err(|e| format!("{}: {e}", mount.display()))?;
        let mount = mount.to_string_lossy().into_owned();
        args.push(mount.clone());
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        command("mount", &["-t", "btrfs", &home, &mount], false, events)?;
        let added = command("btrfs", &args, false, events).map(|_| ());
        let unmounted = command("umount", &[&mount], false, events).map(|_| ());
        added.and(unmounted)
    }

    /// The node of the partition on `disk` whose `column` is `value`, from
    /// udev by way of lsblk: the kernel does not say what repart has just
    /// added.
    fn partition(
        disk: &str,
        column: &str,
        value: &str,
        events: &Sender<Event>,
    ) -> Result<String, String> {
        let columns = format!("PATH,{column}");
        let args = ["--raw", "--noheadings", "--output", &columns, disk];
        let listing = command("lsblk", &args, true, events)?;
        Self::with(&listing, value).ok_or_else(|| format!("{disk} has no partition for /home"))
    }

    fn with(listing: &str, value: &str) -> Option<String> {
        listing.lines().find_map(|line| {
            let (node, found) = line.split_once(' ')?;
            (found == value).then(|| node.to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_disks_are_labelled_after_the_esp() {
        let table = r#"[{"type":"xbootldr","uuid":"1"},{"type":"esp","uuid":"f4535585-242a-489b-b85a-bcd198765e76"}]"#;
        assert_eq!(
            Spread::label(table).unwrap(),
            "losos-home-f4535585-242a-489b-b85a"
        );
        assert!(Spread::label("[]").is_err());
        assert_eq!(Layout::name("/dev/nvme0n1"), "nvme0n1");
    }

    #[test]
    fn homes_partitions_are_found_by_what_they_are() {
        let listing = "/dev/vda \n\
            /dev/vda2 c12a7328-f81f-11d2-ba4b-00a0c93ec93b\n\
            /dev/vda9 933ac7e1-2eb4-4f13-b844-0e14e2aef915\n";
        assert_eq!(
            Spread::with(listing, Spread::HOME).as_deref(),
            Some("/dev/vda9")
        );
        // Another disk under the name of one that was labelled.
        let other = "/dev/sdb \n/dev/sdb1 My\\x20files\n";
        assert_eq!(
            Spread::with(other, "losos-home-f4535585-242a-489b-b85a"),
            None
        );
    }
}
