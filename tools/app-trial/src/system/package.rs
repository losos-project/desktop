//! One package of a system's, as the matrix names it.

use super::System;
use crate::{Failure, app::App};

/// `NAME|ENTRY|URL`. The entry is the app's ID in the system, or `-` for the
/// first app that the package brings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
    name: String,
    entry: Option<String>,
    url: String,
}

impl Package {
    pub fn new(name: &str, entry: &str, url: &str) -> Result<Self, Failure> {
        let letter = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
        let is_word = |word: &str| !word.is_empty() && word.chars().all(letter);
        let is_url = url.starts_with("https://") && !url.contains(char::is_whitespace);
        if !is_word(name) || !is_word(entry) || !is_url || url.contains('"') {
            return Err(format!("{name}|{entry}|{url} is no package").into());
        }
        Ok(Self {
            name: name.to_owned(),
            entry: (entry != "-").then(|| entry.trim_end_matches(".desktop").to_owned()),
            url: url.to_owned(),
        })
    }

    pub fn read(text: &str) -> Result<Self, Failure> {
        let mut parts = text.splitn(3, '|');
        let mut next = || parts.next().unwrap_or_default();
        Self::new(next(), next(), next())
    }

    pub fn words(&self) -> String {
        let entry = self.entry.as_deref().unwrap_or("-");
        format!("{}|{entry}|{}", self.name, self.url)
    }

    pub fn entry(&self) -> Option<&str> {
        self.entry.as_deref()
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// What its file is called once it is downloaded, without the version.
    pub fn file(&self, system: System) -> String {
        format!("{}.{}", self.name, system.extension())
    }

    /// The app, with the version that its file's name has.
    pub fn app(&self, system: System) -> App {
        let file = self.url.rsplit('/').next().unwrap_or_default();
        let version = file.strip_prefix(&self.name).and_then(|rest| {
            let mut endings = system.endings().into_iter();
            let version = endings.find_map(|ending| rest.strip_suffix(ending))?;
            version.strip_prefix(['_', '-'])
        });
        let id = format!("{}.{}", system.name(), self.name);
        App::of_system(&id, version.unwrap_or_default(), system.name())
    }
}

#[cfg(test)]
mod tests;
