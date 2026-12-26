//! Root, /home and swap made by the installer, for an install that encrypts
//! root ([`crate::encrypt`]), spreads /home over several disks
//! ([`crate::spread`]) or has something to put in root ([`crate::catalogue`]).
//! Any other leaves them to the first boot, which finds these already there.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use losos_home_disks::{Blocks, Layout as Spanning};

use crate::catalogue::Catalogue;
use crate::install::{Event, command};

/// What the installer makes root, /home and swap from, when it does so in
/// place of the first boot: the installed system's own repart definitions,
/// with the drop-in that encrypts root, and losos-swap.
#[derive(Debug, Clone)]
pub struct Layout {
    pub definitions: PathBuf,
    pub swap: PathBuf,
    /// The other disks `/home` is to span, by the kernel's names.
    pub beside: Vec<String>,
}

impl Layout {
    /// The kernel's name for the disk at `node`.
    pub(crate) fn name(node: &str) -> &str {
        node.rsplit('/').next().unwrap_or(node)
    }

    /// Makes root, /home and swap on `disk` as first boot would, `/home` so
    /// that it can span the disks `beside` it, and returns repart's summary
    /// of the table. Root is locked to the TPM unless `plain`.
    pub(crate) fn make(
        &self,
        disk: &str,
        work: &Path,
        plain: bool,
        events: &Sender<Event>,
    ) -> Result<String, String> {
        // losos-swap's definition, for this PC's RAM, as first boot would
        // write it into /run/repart.d.
        let more = work.join("repart.d");
        let failed = |e: std::io::Error| format!("{}: {e}", more.display());
        let _ = fs::remove_dir_all(&more);
        fs::create_dir_all(&more).map_err(failed)?;
        let more_text = more.to_string_lossy().into_owned();
        command(&self.swap.to_string_lossy(), &[&more_text], false, events)?;
        let spanning = Spanning {
            blocks: &Blocks::new(Path::new("/sys")),
            disk: Self::name(disk),
        };
        spanning.write(&self.beside, &more).map_err(failed)?;
        if plain {
            // Read after the definitions' own encrypt.conf, by its name.
            let root = more.join("30-root.conf.d");
            fs::create_dir_all(&root).map_err(failed)?;
            fs::write(root.join("plain.conf"), "[Partition]\nEncrypt=off\n").map_err(failed)?;
        }
        let seeded = Catalogue::add(&more, work).map_err(failed)?;
        let made = self.repart(disk, &more_text, plain, events);
        if made.is_err() && seeded {
            // Not for want of a catalogue: once more, as if there were none.
            Catalogue::leave_out(&more, work, events);
            return self.repart(disk, &more_text, plain, events);
        }
        made
    }

    /// Makes what the definitions, and the ones in `more`, say is missing.
    fn repart(
        &self,
        disk: &str,
        more: &str,
        plain: bool,
        events: &Sender<Event>,
    ) -> Result<String, String> {
        let tpm = if plain { "" } else { "auto" };
        // No --empty: the ESP and the /usr slots stay as they are, and
        // repart adds what is missing in the free space behind them. A random
        // seed, or a second install in one session gives /home the UUID of
        // the first, whose disks the kernel still lists, and btrfs then
        // takes no more disks.
        command(
            "systemd-repart",
            &[
                "--dry-run=no",
                "--seed=random",
                &format!("--definitions={}", self.definitions.display()),
                &format!("--definitions={more}"),
                &format!("--tpm2-device={tpm}"),
                "--json=short",
                disk,
            ],
            true,
            events,
        )
    }
}
