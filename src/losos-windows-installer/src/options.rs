//! The command line.
use std::path::PathBuf;

use losos_windows_installer::layout::GIB;
use miette::{Result, bail, miette};

pub(super) const USAGE: &str = "\
usage: losos-windows-installer [--size GB] [--release DIR] [--channel URL] [--dry-run] [--yes] [--insecure-no-verify]
       losos-windows-installer --uninstall [--yes]
       losos-windows-installer --image DISK --release DIR [--loader FILE] [--pubring FILE] [--ram GB] [--yes]";

/// What the program is run for.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    #[default]
    Install,
    Uninstall,
}

#[derive(Default)]
pub(super) struct Options {
    pub(super) task: Task,
    pub(super) size: Option<u64>,
    pub(super) release: Option<PathBuf>,
    pub(super) channel: Option<String>,
    pub(super) dry_run: bool,
    pub(super) yes: bool,
    /// Installs without checking the release's signature, for a build that
    /// has no GPG update key.
    pub(super) insecure_no_verify: bool,
    pub(super) image: Option<PathBuf>,
    pub(super) loader: Option<PathBuf>,
    pub(super) pubring: Option<PathBuf>,
    pub(super) ram: Option<u64>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Options> {
    let mut o = Options::default();
    let gb = |v: String| -> Result<u64> {
        v.trim_end_matches(['G', 'g', 'B', 'b'])
            .parse::<u64>()
            .map(|n| n * GIB)
            .map_err(|_| miette!(help = USAGE, "{v} is not a whole number of GB"))
    };
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| miette!(help = USAGE, "{flag} needs a value"))
        };
        match flag.as_str() {
            "--size" => o.size = Some(gb(value()?)?),
            "--release" => o.release = Some(value()?.into()),
            "--channel" => o.channel = Some(value()?),
            "--image" => o.image = Some(value()?.into()),
            "--loader" => o.loader = Some(value()?.into()),
            "--pubring" => o.pubring = Some(value()?.into()),
            "--ram" => o.ram = Some(gb(value()?)?),
            "--dry-run" => o.dry_run = true,
            "--yes" => o.yes = true,
            "--uninstall" => o.task = Task::Uninstall,
            "--insecure-no-verify" => o.insecure_no_verify = true,
            "--help" | "-h" => {
                bail!(help = USAGE, "LosOS's installer for Windows machines");
            }
            _ => {
                bail!(help = USAGE, "unknown argument {flag}");
            }
        }
    }
    Ok(o)
}
