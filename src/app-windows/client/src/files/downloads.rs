//! What `watch` sees in its folder from one look to the next, and which files
//! of it are whole and new.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A file's size and time of change, which a download in progress keeps
/// changing.
pub(super) type Stamp = (u64, SystemTime);

pub(super) fn look(folder: &Path, extensions: &[String]) -> HashMap<PathBuf, Stamp> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            // Hidden files are browsers' and Files' own business.
            !name.starts_with('.')
                && name.rsplit_once('.').is_some_and(|(_, extension)| {
                    extensions.iter().any(|x| x.eq_ignore_ascii_case(extension))
                })
        })
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some((e.path(), (meta.len(), meta.modified().ok()?)))
        })
        .collect()
}

/// What `watch` has seen of its folder.
pub(super) struct Downloads {
    /// Each file as the last look found it.
    last: HashMap<PathBuf, Stamp>,
    /// Files already there or already handed over, as they were then.
    done: HashMap<PathBuf, Stamp>,
}

impl Downloads {
    /// Files there before watching began are the person's, not new
    /// downloads, and stay where they are.
    pub(super) fn new(now: HashMap<PathBuf, Stamp>) -> Self {
        Downloads {
            last: now.clone(),
            done: now,
        }
    }

    /// The new or changed files that look the same as at the last look.
    pub(super) fn settled(&mut self, now: HashMap<PathBuf, Stamp>) -> Vec<PathBuf> {
        let mut ready: Vec<PathBuf> = now
            .iter()
            .filter(|(path, stamp)| {
                self.last.get(*path) == Some(stamp) && self.done.get(*path) != Some(stamp)
            })
            .map(|(path, _)| path.clone())
            .collect();
        ready.sort();
        // A file removed and downloaded again under its name is new.
        self.done.retain(|path, _| now.contains_key(path));
        self.last = now;
        ready
    }

    pub(super) fn sent(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if let Some(stamp) = self.last.get(path) {
                self.done.insert(path.clone(), *stamp);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::MAC_PACKAGES;
    use std::time::Duration;

    fn at(size: u64, secs: u64) -> Stamp {
        (size, SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
    }

    fn files(list: &[(&str, Stamp)]) -> HashMap<PathBuf, Stamp> {
        list.iter().map(|(p, s)| (PathBuf::from(p), *s)).collect()
    }

    #[test]
    fn hands_over_new_downloads_once_settled() {
        let nothing: Vec<PathBuf> = Vec::new();
        let mut d = Downloads::new(files(&[("old.dmg", at(5, 1))]));
        // Still growing.
        assert_eq!(
            d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(1, 2))])),
            nothing
        );
        assert_eq!(
            d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(9, 3))])),
            nothing
        );
        let ready = d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(9, 3))]));
        assert_eq!(ready, [PathBuf::from("new.dmg")]);
        d.sent(&ready);
        assert_eq!(
            d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(9, 3))])),
            nothing
        );
        // Downloaded again under the same name.
        d.settled(files(&[("old.dmg", at(5, 1))]));
        d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(9, 8))]));
        let again = d.settled(files(&[("old.dmg", at(5, 1)), ("new.dmg", at(9, 8))]));
        assert_eq!(again, [PathBuf::from("new.dmg")]);
    }

    #[test]
    fn a_guest_that_cannot_be_reached_is_tried_again() {
        let mut d = Downloads::new(HashMap::new());
        d.settled(files(&[("a.pkg", at(3, 1))]));
        assert_eq!(d.settled(files(&[("a.pkg", at(3, 1))])).len(), 1);
        // Not sent: the next look offers it again.
        assert_eq!(d.settled(files(&[("a.pkg", at(3, 1))])).len(), 1);
    }

    #[test]
    fn looks_only_at_packages() {
        let dir = std::env::temp_dir().join(format!("app-windows-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "Tool.DMG",
            "Setup.pkg",
            "notes.txt",
            ".hidden.dmg",
            "Tool.dmg.part",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let extensions: Vec<String> = MAC_PACKAGES.iter().map(ToString::to_string).collect();
        let mut found: Vec<String> = look(&dir, &extensions)
            .into_keys()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(found, ["Setup.pkg", "Tool.DMG"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
