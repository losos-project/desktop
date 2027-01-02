//! The release key's signature on `SHA256SUMS`, beside the GPG one.
//!
//! sysupdate checks only the GPG signature, so this one is checked here,
//! before the disk is erased and again before the mirror hands sysupdate
//! anything ([`crate::install`]).
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::mpsc::Sender;

use crate::github::File;
use crate::install::{Event, command};
use crate::stage::{self, Staged};

const MANIFEST: &str = "SHA256SUMS";

/// The signature's name, as sysupdate's files are named.
pub const SIGNATURE: &str = "SHA256SUMS.sig";

/// Where an ISO that carries a release key has the program that checks it
/// (nixos/installer/release-key.nix).
pub const PROGRAM: &str = "/etc/losos/release-signed";

/// What to do about a release whose signature is wrong.
const ADVICE: &str = "Download the newest LosOS Desktop installer and start again from that. \
                      If it refuses the release too, do not install that release by other means.";

/// The program that says whether a manifest is signed with the release key.
#[derive(Debug, Clone, Copy)]
pub struct ReleaseKey<'a> {
    pub program: &'a Path,
}

impl ReleaseKey<'_> {
    #[must_use]
    pub fn on_this_iso() -> Self {
        ReleaseKey {
            program: Path::new(PROGRAM),
        }
    }

    /// Refuses `files` unless the key signed their manifest, and leaves them
    /// naming the copy in `work` that was checked.
    ///
    /// # Errors
    /// When the key did not sign it, or a file is missing or cannot be copied.
    pub fn check(
        &self,
        files: &mut BTreeMap<String, Staged>,
        work: &Path,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        // An ISO without a key checks nothing here.
        if !self.carried() {
            return Ok(());
        }
        // Copied first: a release disk is another machine's to write.
        fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
        let sums = Self::copy(files, MANIFEST, work)?;
        let signature = Self::copy(files, SIGNATURE, work)?;
        command(
            &self.program.to_string_lossy(),
            &[&sums, &signature],
            false,
            events,
        )
        .map_err(|_| {
            format!("This release is not signed with the LosOS Desktop release key. {ADVICE}")
        })?;
        Ok(())
    }

    /// The same check on the release an index lists, before the disk is erased.
    /// Returns the two files it fetched, or `None` on an ISO without a key.
    ///
    /// # Errors
    /// As [`Self::check`] fails, or when either file cannot be fetched.
    pub fn check_listed(
        &self,
        files: &BTreeMap<String, File>,
        work: &Path,
        events: &Sender<Event>,
    ) -> Result<Option<BTreeMap<String, Staged>>, String> {
        if !self.carried() {
            return Ok(None);
        }
        let mut signed = BTreeMap::new();
        for name in [MANIFEST, SIGNATURE] {
            let file = files.get(name).ok_or_else(|| Self::unsigned(name))?;
            signed.insert(name.to_owned(), file.clone());
        }
        // Emptied, or aria2 goes on from what an earlier try left.
        let dir = work.join("offered");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut files = stage::fetch(&signed, &dir, work, events)?;
        self.check(&mut files, work, events)?;
        Ok(Some(files))
    }

    /// Whether this ISO carries a key. A program that is there and cannot be
    /// run refuses every release, rather than leaving the check out.
    fn carried(&self) -> bool {
        !matches!(self.program.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound)
    }

    fn unsigned(missing: &str) -> String {
        format!(
            "This release carries no {missing}, so the LosOS Desktop release key cannot vouch for it. \
             On a release disk, add the release's own {missing}. \
             Otherwise download the newest LosOS Desktop installer and start again from that."
        )
    }

    fn copy(
        files: &mut BTreeMap<String, Staged>,
        name: &str,
        work: &Path,
    ) -> Result<String, String> {
        let file = files.get_mut(name).ok_or_else(|| Self::unsigned(name))?;
        let [path] = file.paths.as_mut_slice() else {
            return Err(format!("The release's {name} is not one file."));
        };
        let copy = work.join(name);
        file.size = fs::copy(&*path, &copy).map_err(|e| format!("{}: {e}", path.display()))?;
        path.clone_from(&copy);
        Ok(copy.to_string_lossy().into_owned())
    }
}
