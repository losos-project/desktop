//! The text in a repository that people see.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Literal;

/// A text in the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    english: String,
    home: PathBuf,
    place: String,
    areas: BTreeSet<String>,
}

/// All the text of a repository.
#[derive(Debug, Default)]
pub struct Sources {
    texts: Vec<Text>,
}

impl Text {
    /// The text, in English.
    #[must_use]
    pub fn english(&self) -> &str {
        &self.english
    }

    /// The folder of the crate it is from, which says where its translations
    /// are ([`Catalogue`](crate::Catalogue)).
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The first place it is at, as `path:line`.
    #[must_use]
    pub fn place(&self) -> &str {
        &self.place
    }

    /// The name of the crate that its translations are with.
    #[must_use]
    pub fn area(&self) -> &str {
        Self::named(&self.home)
    }

    /// A crate's name, which is that of its folder.
    fn named(folder: &Path) -> &str {
        let name = folder.file_name().and_then(|name| name.to_str());
        name.unwrap_or_default()
    }

    /// Whether one of these crates says it, be it that one or another.
    #[must_use]
    pub fn is_in(&self, crates: &[&str]) -> bool {
        crates.iter().any(|name| self.areas.contains(*name))
    }
}

impl Sources {
    /// What is in the files that git knows in `repository`.
    ///
    /// # Errors
    /// When git or a file cannot be read.
    pub fn read(repository: &Path) -> Result<Self, String> {
        let listed = Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(["ls-files", "-z", "--", "*.rs", "*.desktop"])
            .output()
            .map_err(|error| format!("git: {error}"))?;
        if !listed.status.success() {
            return Err(String::from_utf8_lossy(&listed.stderr).into_owned());
        }
        let listed = String::from_utf8_lossy(&listed.stdout);
        let mut found = BTreeMap::new();
        let mut order = 0;
        for path in listed.split('\0').filter(|path| Self::counts(path)) {
            let whole = repository.join(path);
            // Git may list what the checkout leaves out.
            let Ok(source) = std::fs::read_to_string(&whole) else {
                continue;
            };
            let Some(home) = Self::home(repository, path) else {
                continue;
            };
            for (line, english) in Self::texts_in(path, &source) {
                order += 1;
                let (_, text) = found.entry(english.clone()).or_insert_with(|| {
                    let text = Text {
                        english,
                        home: home.clone(),
                        place: format!("{path}:{line}"),
                        areas: BTreeSet::new(),
                    };
                    (order, text)
                });
                text.areas.insert(Text::named(&home).to_owned());
            }
        }
        let mut texts: Vec<_> = found.into_values().collect();
        texts.sort_by_key(|(order, _)| *order);
        Ok(Self {
            texts: texts.into_iter().map(|(_, text)| text).collect(),
        })
    }

    /// Every text once, in the order of the files.
    #[must_use]
    pub fn texts(&self) -> &[Text] {
        &self.texts
    }

    /// The text that reads like this.
    #[must_use]
    pub fn find(&self, english: &str) -> Option<&Text> {
        self.texts.iter().find(|text| text.english == english)
    }

    fn counts(path: &str) -> bool {
        !path.is_empty()
            && !path
                .split('/')
                .any(|part| matches!(part, "tests" | "tests.rs"))
    }

    /// The folder that holds the nearest `Cargo.toml`.
    fn home(repository: &Path, path: &str) -> Option<PathBuf> {
        let mut folders = Path::new(path).ancestors().skip(1);
        folders
            .find(|folder| repository.join(folder).join("Cargo.toml").is_file())
            .map(PathBuf::from)
    }

    /// The texts of a file, and the lines they are on.
    #[must_use]
    pub fn texts_in(path: &str, source: &str) -> Vec<(usize, String)> {
        if path.ends_with(".desktop") {
            Self::in_entry(source)
        } else {
            Self::in_code(source)
        }
    }

    /// What `t!` and `mark!` get.
    fn in_code(source: &str) -> Vec<(usize, String)> {
        let calls = source.match_indices("!(").filter_map(|(at, call)| {
            let before = source[..at].rsplit('\n').next()?;
            let name = before.rsplit(|letter: char| letter != '_' && !letter.is_alphanumeric());
            let called = matches!(name.into_iter().next(), Some("t" | "mark"));
            if !called || before.trim_start().starts_with("//") {
                return None;
            }
            let literal = Literal::at(source[at + call.len()..].trim_start())?;
            let (text, _) = literal.into_parts();
            Some((source[..at].matches('\n').count() + 1, text))
        });
        calls.collect()
    }

    /// What a desktop entry says to people.
    fn in_entry(source: &str) -> Vec<(usize, String)> {
        let lines = source.lines().enumerate().filter_map(|(at, line)| {
            let (key, text) = line.split_once('=')?;
            matches!(key, "Name" | "GenericName" | "Comment").then(|| (at + 1, text.to_owned()))
        });
        lines.collect()
    }
}
