//! The translations of a repository: `locales/CRATE/LANGUAGE.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::literal::Quoted;
use crate::{Language, Line, Sources, Text};

/// A file of translations, each by its English text.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entries(BTreeMap<String, String>);

impl Entries {
    /// What a file says.
    #[must_use]
    pub fn of(toml: &str) -> Self {
        let lines = toml.lines().map(Line::of);
        Self(
            lines
                .filter_map(|line| match line {
                    Line::Value(english, text) => Some((english, text)),
                    Line::Table(_) | Line::Other => None,
                })
                .collect(),
        )
    }

    /// Has `text` be the translation of `english`.
    pub fn add(&mut self, english: &str, text: &str) {
        self.0.insert(english.to_owned(), text.to_owned());
    }

    /// Takes out what `stays` says no to, by its English text.
    pub fn keep(&mut self, stays: impl Fn(&str) -> bool) {
        self.0.retain(|english, _| stays(english));
    }

    /// The file, one line for each.
    #[must_use]
    pub fn toml(&self) -> String {
        self.0
            .iter()
            .fold(String::new(), |mut toml, (english, text)| {
                // Writing to a String cannot fail.
                let _ = writeln!(toml, "{} = {}", Quoted::new(english), Quoted::new(text));
                toml
            })
    }
}

/// The folders with translations.
///
/// Most are `locales/CRATE/`. A crate that other repositories build, each
/// crate by itself, has a folder `locales/` inside.
#[derive(Debug)]
pub struct Catalogue(PathBuf);

impl Catalogue {
    /// That of `repository`.
    #[must_use]
    pub fn of(repository: &Path) -> Self {
        Self(repository.to_owned())
    }

    fn file(&self, text: &Text, language: &Language) -> PathBuf {
        let own = self.0.join(text.home()).join("locales");
        let folder = if text.home().as_os_str().is_empty() || !own.is_dir() {
            self.0.join("locales").join(text.area())
        } else {
            own
        };
        folder.join(format!("{}.toml", language.tag()))
    }

    /// The translations beside that of `text`, none if there is no file yet.
    #[must_use]
    pub fn entries(&self, text: &Text, language: &Language) -> Entries {
        let toml = std::fs::read_to_string(self.file(text, language));
        Entries::of(&toml.unwrap_or_default())
    }

    /// Writes the file that the translation of `text` is in, or removes it if
    /// nothing is left.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save(&self, text: &Text, language: &Language, entries: &Entries) -> Result<(), String> {
        let file = self.file(text, language);
        let written = if entries.0.is_empty() {
            std::fs::remove_file(&file)
        } else {
            let folder = file.parent().unwrap_or(&self.0);
            std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, entries.toml()))
        };
        written.map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The English texts of `sources` that have a translation.
    #[must_use]
    pub fn known(&self, sources: &Sources, language: &Language) -> BTreeSet<String> {
        let homes: BTreeMap<&Path, &Text> = sources
            .texts()
            .iter()
            .map(|text| (text.home(), text))
            .collect();
        let files = homes.into_values().map(|text| self.entries(text, language));
        files.flat_map(|entries| entries.0.into_keys()).collect()
    }
}
