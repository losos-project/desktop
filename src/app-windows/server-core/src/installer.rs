//! Which program on a disc, or in a folder that came with one, to start.

use std::fs;
use std::path::{Path, PathBuf};

/// Told from the names in the folder, as Windows' own `AutoPlay` does.
pub struct Installer {
    folder: PathBuf,
    names: Vec<String>,
}

impl Installer {
    /// The program to start in `folder`. None if there is none, or if only
    /// the person can tell which.
    #[must_use]
    pub fn of(folder: &Path) -> Option<PathBuf> {
        let mut own = Self::look(folder);
        // An archive often has all it holds in one folder.
        if let [only] = own.names.as_slice() {
            let inner = own.folder.join(only);
            if inner.is_dir() {
                own = Self::look(&inner);
            }
        }
        let name = own.named_by_disc().or_else(|| own.told_by_name())?;
        Some(own.folder.join(name))
    }

    fn look(folder: &Path) -> Self {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        Self {
            folder: folder.to_owned(),
            names: names.collect(),
        }
    }

    fn find(&self, wanted: &str) -> Option<String> {
        let mut names = self.names.iter();
        names
            .find(|name| name.eq_ignore_ascii_case(wanted))
            .cloned()
    }

    /// What its `autorun.inf` names, without the words that follow it.
    fn named_by_disc(&self) -> Option<String> {
        let about = fs::read(self.folder.join(self.find("autorun.inf")?)).ok()?;
        // Its few words are the same in every old encoding of Windows', and
        // UTF-16 has a zero beside each letter.
        let letters: Vec<u8> = about.into_iter().filter(|byte| *byte != 0).collect();
        let text = String::from_utf8_lossy(&letters).into_owned();
        let command = text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            let is_it = key.trim().eq_ignore_ascii_case("open");
            is_it.then(|| value.trim().to_owned())
        })?;
        let program = match command.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?.0,
            None => command.split_whitespace().next()?,
        };
        // It is on the disc, and nowhere else.
        let program = program.trim_start_matches(['.', '\\']);
        let parts: Vec<&str> = program.split(['\\', '/']).collect();
        let is_inside = !parts.iter().any(|part| *part == ".." || part.contains(':'));
        let path: PathBuf = parts.iter().collect();
        (is_inside && self.folder.join(&path).is_file())
            .then(|| path.to_str().map(str::to_owned))
            .flatten()
    }

    fn told_by_name(&self) -> Option<String> {
        let usual = ["setup.exe", "install.exe", "installer.exe", "setup.msi"];
        if let Some(name) = usual.into_iter().find_map(|name| self.find(name)) {
            return Some(name);
        }
        [".msi", ".exe", ".msix"].into_iter().find_map(|ending| {
            let mut names = self.names.iter();
            let first = names.find(|name| name.to_lowercase().ends_with(ending))?;
            let has_more = names.any(|name| name.to_lowercase().ends_with(ending));
            (!has_more).then(|| first.clone())
        })
    }
}

#[cfg(test)]
mod tests;
