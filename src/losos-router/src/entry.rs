//! Desktop entries: which apps there are, and what each says it opens.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{places::Places, system::System};

/// An app that opens files.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    id: String,
    name: String,
    icon: String,
    exec: String,
    types: Vec<String>,
    /// The system it is in, unless it runs here.
    system: Option<System>,
}

/// All of them, by id.
#[derive(Clone, Debug, Default)]
pub struct Entries(BTreeMap<String, Entry>);

impl Entries {
    /// The first folder that names an app says what it is, or that it is
    /// hidden, as for any desktop.
    pub fn installed(places: &Places) -> Self {
        let mut found: BTreeMap<String, Option<Entry>> = BTreeMap::new();
        for folder in places.data().iter().map(|data| data.join("applications")) {
            for path in Self::files(&folder) {
                let Some(id) = Self::id(&folder, &path) else {
                    continue;
                };
                found.entry(id).or_insert_with_key(|id| {
                    let text = fs::read_to_string(&path).ok()?;
                    Entry::parse(id, &text)
                });
            }
        }
        let there = found
            .into_iter()
            .filter_map(|(id, entry)| Some((id, entry?)));
        Self(there.collect())
    }

    fn files(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut left = vec![folder.to_owned()];
        while let Some(folder) = left.pop() {
            for file in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = file.path();
                if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                    left.push(path);
                } else if path.extension().is_some_and(|end| end == "desktop") {
                    found.push(path);
                }
            }
        }
        found
    }

    /// The file's name, where a folder's name and a dash stand for a folder.
    fn id(folder: &Path, path: &Path) -> Option<String> {
        let inner = path.strip_prefix(folder).ok()?;
        Some(inner.to_str()?.replace('/', "-"))
    }

    /// The app `id`, with or without `.desktop` after it.
    pub fn find(&self, id: &str) -> Option<&Entry> {
        let whole = || self.0.get(&format!("{id}.desktop"));
        self.0.get(id).or_else(whole)
    }

    pub fn all(&self) -> impl Iterator<Item = &Entry> {
        self.0.values()
    }
}

impl Entry {
    /// The app that `text` describes, unless it is none or is hidden.
    pub fn parse(id: &str, text: &str) -> Option<Self> {
        let of = |key| Self::value(text, key);
        if of("Type")? != "Application" || of("Hidden").is_some_and(|value| value == "true") {
            return None;
        }
        let types = of("MimeType").unwrap_or_default();
        let types = types
            .split(';')
            .map(str::trim)
            .filter(|one| !one.is_empty());
        let system = System::all().into_iter().find(|system| {
            let own = id.strip_prefix(system.key());
            own.is_some_and(|rest| rest.starts_with('.')) && of("X-App-Windows-Guest").is_some()
        });
        Some(Self {
            id: id.to_owned(),
            name: of("Name")?,
            icon: of("Icon").unwrap_or_default(),
            exec: of("Exec")?,
            types: types.map(str::to_owned).collect(),
            system,
        })
    }

    /// The value of `key` in the entry itself. What follows are its actions,
    /// with names and programs of their own.
    fn value(text: &str, key: &str) -> Option<String> {
        text.lines()
            .map(str::trim)
            .skip_while(|line| *line != "[Desktop Entry]")
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim_end() == key)
            .map(|(_, value)| Self::unescape(value.trim_start()))
    }

    fn unescape(value: &str) -> String {
        let mut out = String::new();
        let mut letters = value.chars();
        while let Some(letter) = letters.next() {
            if letter != '\\' {
                out.push(letter);
                continue;
            }
            match letters.next() {
                Some('s') => out.push(' '),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => {}
            }
        }
        out
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn icon(&self) -> &str {
        &self.icon
    }

    pub fn exec(&self) -> &str {
        &self.exec
    }

    pub const fn system(&self) -> Option<System> {
        self.system
    }

    pub fn opens(&self, kind: &str) -> bool {
        self.types.iter().any(|one| one == kind)
    }
}

#[cfg(test)]
mod tests;
