//! The only record of which files each person picked for which machine.
//!
//! A machine that belongs to nobody in particular serves everyone who signs
//! in, so what one person picked for it is no business of the next: every
//! grant is one person's and one machine's. A machine is known by its libvirt
//! UUID, not its name, so a new machine under an old name starts with nothing.

use std::collections::HashMap;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use zvariant::OwnedValue;

use crate::{response, result_uris, Body, ACCOUNT, FILE_CHOOSER, SCREENSHOT};

/// What a machine may do with one file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub read: bool,
    pub write: bool,
    /// A folder: what is under it is granted with it.
    #[serde(default)]
    pub tree: bool,
}

impl Access {
    /// What the files in an answer from `interface` are handed over for:
    /// a file chooser's to be written, unless the person ticked "read-only".
    fn of(interface: &str, results: &HashMap<String, OwnedValue>) -> Option<Self> {
        let write = match interface {
            FILE_CHOOSER => results
                .get("writable")
                .is_none_or(|writable| bool::try_from(writable) != Ok(false)),
            SCREENSHOT | ACCOUNT => false,
            _ => return None,
        };
        Some(Access {
            read: true,
            write,
            tree: false,
        })
    }
}

/// Whose files, and which machine's to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder<'a> {
    /// The person who picked them, by uid.
    pub person: u32,
    /// The machine, by its libvirt UUID.
    pub machine: &'a str,
}

type Files = HashMap<PathBuf, Access>;
/// By person, then by machine.
type Held = HashMap<u32, HashMap<String, Files>>;

/// Every grant, kept in a file so a restart of the relay forgets none.
pub struct Grants {
    held: Mutex<Held>,
    file: PathBuf,
}

impl Grants {
    /// The grants kept in `file`. One from before grants had a person does
    /// not read as these, and is dropped: nobody can say whose they were.
    #[must_use]
    pub fn open(file: &Path) -> Self {
        let held = std::fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Grants {
            held: Mutex::new(held),
            file: file.to_owned(),
        }
    }

    /// Records the files a reply hands a machine.
    ///
    /// # Panics
    /// If another thread panicked while it held the grants.
    pub fn grant(&self, holder: Holder, interface: &str, body: &Body) {
        let Some((0, results)) = response(body) else {
            return;
        };
        let Some(access) = Access::of(interface, &results) else {
            return;
        };
        let paths: Vec<PathBuf> = result_uris(&results)
            .iter()
            .filter_map(|uri| crate::path_from_uri(uri))
            .collect();
        if paths.is_empty() {
            return;
        }
        let mut held = self.held.lock().unwrap();
        let files = held
            .entry(holder.person)
            .or_default()
            .entry(holder.machine.to_owned())
            .or_default();
        for path in paths {
            // Not following a link: a folder is one the person picked as
            // a folder.
            let tree = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
            info!(?holder, path = %path.display(), tree, "picked for the machine");
            files.insert(path, Access { tree, ..access });
        }
        if let Err(e) = self.keep(&held) {
            warn!(error = %e, file = %self.file.display(), "grants not kept");
        }
    }

    /// Whether the machine may do `check` to `path`: a file picked for it,
    /// or anything under a folder picked for it.
    pub fn allowed(&self, holder: Holder, path: &Path, check: impl Fn(&Access) -> bool) -> bool {
        let exact = self.files(holder).get(path).is_some_and(&check);
        exact || self.under_tree(holder, path, check)
    }

    /// Whether `path` is strictly under a folder picked for the machine, by
    /// its name and by where it really is: a link in the folder that
    /// leads out of it does not take the machine along.
    pub fn under_tree(&self, holder: Holder, path: &Path, check: impl Fn(&Access) -> bool) -> bool {
        self.files(holder)
            .iter()
            .filter(|(_, access)| access.tree && check(access))
            .any(|(root, _)| Self::within(root, path))
    }

    fn files(&self, holder: Holder) -> Files {
        self.held
            .lock()
            .unwrap()
            .get(&holder.person)
            .and_then(|machines| machines.get(holder.machine))
            .cloned()
            .unwrap_or_default()
    }

    /// Writes them all down, for root alone to read: they name what people
    /// have in their homes.
    fn keep(&self, held: &Held) -> io::Result<()> {
        let fresh = self.file.with_extension("new");
        let _ = std::fs::remove_file(&fresh);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&fresh)?
            .write_all(&serde_json::to_vec(held)?)?;
        std::fs::rename(fresh, &self.file)
    }

    /// Whether `path` is strictly under `root`: every part of it a plain
    /// name, and the deepest part that exists, links followed, still under
    /// `root` with its links followed.
    fn within(root: &Path, path: &Path) -> bool {
        let Ok(rest) = path.strip_prefix(root) else {
            return false;
        };
        let plain = rest.components().all(|c| matches!(c, Component::Normal(_)));
        if rest.as_os_str().is_empty() || !plain {
            return false;
        }
        let Ok(root) = root.canonicalize() else {
            return false;
        };
        // The file itself may be new, and so may folders above it. A link as
        // the last part is no file of the folder: reading it would lead out of
        // it, and writing it is not what was picked.
        if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
            return false;
        }
        path.ancestors()
            .skip(1)
            .find_map(|dir| dir.canonicalize().ok())
            .is_some_and(|real| real.starts_with(&root))
    }
}

#[cfg(test)]
mod tests;
