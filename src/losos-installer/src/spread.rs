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
use std::time::Duration;

use losos_home_disks::{Blocks, Home, Layout as Spanning};

use crate::busy::forget_partitions;
use crate::choice::Choice;
use crate::encrypt::Layout;
use crate::install::{Event, command, wait_for};
use crate::serve::Config;

/// The disks beside the system's.
#[derive(Debug, Clone)]
pub struct Spread {
    /// What root, /home and swap are made from.
    layout: Layout,
    more: Vec<PathBuf>,
}

impl Spread {
    /// The kernel's own view of the disks.
    const SYS: &'static str = "/sys";

    /// The spread `choice` asks for, `None` for a single disk.
    pub fn over(config: &Config, choice: &Choice) -> Option<Self> {
        let layout = config.encryption.clone()?;
        let more: Vec<PathBuf> = choice.more.iter().map(|d| d.path.clone()).collect();
        (!more.is_empty()).then_some(Self { layout, more })
    }

    /// The kernel's name for the disk at `node`.
    fn name(node: &str) -> &str {
        node.rsplit('/').next().unwrap_or(node)
    }

    /// Writes into `definitions` what repart does differently on `disk`
    /// because of the disks that belong to it, if any do.
    pub(crate) fn definitions(disk: &str, definitions: &Path) -> Result<(), String> {
        let blocks = Blocks::new(Path::new(Self::SYS));
        let layout = Spanning {
            blocks: &blocks,
            disk: Self::name(disk),
        };
        layout
            .write(definitions)
            .map(|_| ())
            .map_err(|e| format!("{}: {e}", definitions.display()))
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
            command("systemd-repart", &args, false, events)?;
        }
        Ok(())
    }

    /// Makes root, /home and swap on `disk`, where `make` says they are not
    /// there yet, and adds the other disks to /home.
    pub(crate) fn join(
        &self,
        disk: &str,
        work: &Path,
        make: bool,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        if make {
            self.layout.make(disk, work, true, events)?;
        }
        command("udevadm", &["settle"], false, events)?;
        let home = Self::home(disk)?;
        wait_for(&home, Duration::from_secs(10))?;
        let mount = work.join("home");
        fs::create_dir_all(&mount).map_err(|e| format!("{}: {e}", mount.display()))?;
        let (home, mount) = (home.to_string_lossy(), mount.to_string_lossy());
        command("mount", &["-t", "btrfs", &home, &mount], false, events)?;
        let added = Self::add(disk, &mount, events);
        let unmounted = command("umount", &[&mount], false, events).map(|_| ());
        added.and(unmounted)
    }

    /// `/home`'s partition on `disk`, by the label losos-home-disks gave it.
    fn home(disk: &str) -> Result<PathBuf, String> {
        Blocks::new(Path::new(Self::SYS))
            .partitions()
            .into_iter()
            .find(|p| p.disk == Self::name(disk) && p.label.starts_with(Spanning::HOME))
            .map(|p| Path::new("/dev").join(p.name))
            .ok_or_else(|| format!("systemd-repart made no /home on {disk}"))
    }

    fn add(disk: &str, mount: &str, events: &Sender<Event>) -> Result<(), String> {
        let sys = Path::new(Self::SYS);
        let blocks = Blocks::new(sys);
        let missing: Vec<String> = Home::new(&blocks, sys)
            .missing(Self::name(disk))?
            .iter()
            .map(|node| node.to_string_lossy().into_owned())
            .collect();
        let mut args = vec!["device", "add", "--force"];
        args.extend(missing.iter().map(String::as_str));
        args.push(mount);
        command("btrfs", &args, false, events).map(|_| ())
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
        assert_eq!(Spread::name("/dev/nvme0n1"), "nvme0n1");
    }
}
