//! Root, /home and swap made by the installer, for an install that encrypts
//! root ([`crate::encrypt`]) or spreads /home over several disks
//! ([`crate::spread`]). Any other leaves them to the first boot, which finds
//! these already there.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::install::{Event, command};
use crate::spread::Spread;

/// What the installer makes root, /home and swap from, when it does so in
/// place of the first boot: the installed system's own repart definitions,
/// with the drop-in that encrypts root, and losos-swap.
#[derive(Debug, Clone)]
pub struct Layout {
    pub definitions: PathBuf,
    pub swap: PathBuf,
}

impl Layout {
    /// Makes root, /home and swap on `disk` as first boot would, spread as
    /// the disks that belong to it ask (losos-home-disks), and returns
    /// repart's summary of the table. Root is locked to the TPM unless
    /// `plain`.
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
        Spread::definitions(disk, &more)?;
        if plain {
            // Read after the definitions' own encrypt.conf, by its name.
            let root = more.join("30-root.conf.d");
            fs::create_dir_all(&root).map_err(failed)?;
            fs::write(root.join("plain.conf"), "[Partition]\nEncrypt=off\n").map_err(failed)?;
        }
        let tpm = if plain { "" } else { "auto" };
        // No --empty: the ESP and the /usr slots stay as they are, and
        // repart adds what is missing in the free space behind them.
        command(
            "systemd-repart",
            &[
                "--dry-run=no",
                &format!("--definitions={}", self.definitions.display()),
                &format!("--definitions={more_text}"),
                &format!("--tpm2-device={tpm}"),
                "--json=short",
                disk,
            ],
            true,
            events,
        )
    }
}
