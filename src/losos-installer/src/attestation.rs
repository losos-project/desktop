//! GitHub's attestation of a release, asked for after the release key's
//! signature ([`crate::signature`]) and at the same moments: before the disk
//! is erased, and again before sysupdate is handed anything.
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::install::{Event, command};
use crate::signature::PROGRAM;
use crate::stage::Staged;

/// The program that says whether GitHub attested a manifest.
#[derive(Debug, Clone)]
pub struct Attestation {
    program: PathBuf,
}

impl Attestation {
    /// A copy of the attestation on a release disk, for an install without a
    /// network.
    #[must_use]
    pub const fn file_name() -> &'static str {
        "attestation.json"
    }

    #[must_use]
    pub fn by(program: &Path) -> Self {
        Self {
            program: program.to_owned(),
        }
    }

    /// An ISO has the program beside the one that checks the release key's
    /// signature (nixos/installer/release-key.nix).
    #[must_use]
    pub fn on_this_iso() -> Self {
        Self::by(&Path::new(PROGRAM).with_file_name("release-attested"))
    }

    /// Refuses `files` unless GitHub attested their manifest, by the copy
    /// among them or by one the program fetches.
    ///
    /// # Errors
    /// When there is no attestation that holds, or no manifest.
    pub fn check(
        &self,
        files: &BTreeMap<String, Staged>,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        // Missing, it is not asked for. There and broken, it refuses.
        if matches!(self.program.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
            return Ok(());
        }
        let path = |name: &str| match files.get(name)?.paths.as_slice() {
            [path] => Some(path.to_string_lossy().into_owned()),
            _ => None,
        };
        let manifest = path("SHA256SUMS").ok_or("This release has no SHA256SUMS.")?;
        let copy = path(Self::file_name());
        let arguments: Vec<&str> = [Some(&manifest), copy.as_ref()]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        command(&self.program.to_string_lossy(), &arguments, false, events)
            .map(drop)
            .map_err(|_| {
                format!(
                    "GitHub does not confirm that this release is LosOS Desktop's. \
                     A release that came out minutes ago may only need a little more time. \
                     Without a network, add the release's {} to the release disk. \
                     If this goes on, do not install that release by other means.",
                    Self::file_name()
                )
            })
    }
}
