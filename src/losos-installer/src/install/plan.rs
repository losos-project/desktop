//! What an install is told before it starts: its disks, where the release
//! comes from, and what the person asked for.
use std::path::PathBuf;

use super::Step;
use crate::catalogue::Catalogue;
use crate::choice::Choice;
use crate::encrypt;
use crate::spread::Spread;

#[derive(Debug, Clone)]
pub struct Plan {
    /// The disks, all of them to be erased.
    pub disks: Choice,
    pub repart_definitions: PathBuf,
    pub sysupdate_templates: PathBuf,
    pub esp: PathBuf,
    pub work: PathBuf,
    /// The channel's URL, as the transfers' sources name it.
    pub source: Option<String>,
    /// The channel's index on the documentation site, when the OS updates
    /// from GitHub Releases through it (update-source.nix): which release
    /// assets make up each file, so the installer can fetch them itself.
    pub index: Option<String>,
    /// The GitHub release to install from, when the ISO knows its own.
    pub release: Option<GitHub>,
    /// A directory holding a release (its SHA256SUMS, SHA256SUMS.gpg and the
    /// files they list), used in place of the channel when [`super::has_release`]
    /// says one is there.
    pub local: Option<PathBuf>,
    /// A program that makes the disk start on a legacy BIOS PC, run with
    /// the disk as its argument once the system is on it. The OS passes
    /// its Limine installer here (bios.nix); UEFI firmware ignores
    /// what it writes.
    pub bios_boot: Option<PathBuf>,
    /// Root encrypted with this PIN, laid out as this says, when the person
    /// asked for a PIN at startup.
    pub encrypt: Option<(encrypt::Layout, Pin)>,
    /// The other disks `/home` is spread over, when more than one was picked.
    pub spread: Option<Spread>,
    /// Flathub's catalogue, for the new system's root.
    pub catalogue: Option<Catalogue>,
}

/// A PIN, kept out of every `{:?}` a plan is printed with.
#[derive(Clone, PartialEq, Eq)]
pub struct Pin(pub String);

impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin(…)")
    }
}

impl Plan {
    /// The steps this install takes, in order.
    #[must_use]
    pub fn steps(&self) -> Vec<Step> {
        Step::ALL
            .into_iter()
            .filter(|s| match s {
                Step::Catalogue => self.catalogue.is_some(),
                Step::Encrypt => self.encrypt.is_some(),
                Step::Spread => self.spread.is_some(),
                _ => true,
            })
            .collect()
    }
}

/// Which GitHub release an online install reads ([`crate::github`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHub {
    /// `owner/name`.
    pub repo: String,
    /// The cadence the ISO was built for, `losos.channel`.
    pub channel: String,
    /// The version the ISO was built as, `losos.version`.
    pub version: String,
    /// The architecture's name in release file names.
    pub arch: String,
}
