//! The release key's signature on `SHA256SUMS`, beside the GPG one.
//!
//! sysupdate checks only the GPG signature, so this one is checked here,
//! before the mirror hands sysupdate anything ([`crate::install`]).
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

use crate::install::{Event, command};
use crate::stage::Staged;

/// The signature's name, as sysupdate's files are named.
pub const SIGNATURE: &str = "SHA256SUMS.sig";

/// Where an ISO that carries a release key has the program that checks it
/// (nixos/installer/release-key.nix).
pub const PROGRAM: &str = "/etc/losos/release-signed";

/// The program that says whether a manifest is signed with the release key.
#[derive(Debug, Clone, Copy)]
pub struct ReleaseKey<'a> {
    pub program: &'a Path,
}

impl ReleaseKey<'_> {
    /// Refuses `files` unless the key signed their manifest, and leaves them
    /// naming the copy in `work` that was checked: a release disk is another
    /// machine's to write. An ISO without a key checks nothing here.
    pub fn check(
        &self,
        files: &mut BTreeMap<String, Staged>,
        work: &Path,
        events: &Sender<Event>,
    ) -> Result<(), String> {
        if !self.program.exists() {
            return Ok(());
        }
        fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
        let sums = Self::copy(files, "SHA256SUMS", work)?;
        let signature = Self::copy(files, SIGNATURE, work)?;
        command(
            &self.program.to_string_lossy(),
            &[&sums, &signature],
            false,
            events,
        )
        .map_err(|_| "The release is not signed with the LosOS Desktop release key.".to_owned())?;
        Ok(())
    }

    fn copy(
        files: &mut BTreeMap<String, Staged>,
        name: &str,
        work: &Path,
    ) -> Result<String, String> {
        let [path] = files
            .get_mut(name)
            .map(|file| file.paths.as_mut_slice())
            .unwrap_or_default()
        else {
            return Err(format!("The release carries no {name}."));
        };
        let copy = work.join(name);
        fs::copy(&*path, &copy).map_err(|e| format!("{}: {e}", path.display()))?;
        path.clone_from(&copy);
        Ok(copy.to_string_lossy().into_owned())
    }
}
