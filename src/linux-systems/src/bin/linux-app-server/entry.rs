//! Desktop entries: what each app says of itself.

use std::path::{Path, PathBuf};

use crate::exec::Exec;

/// An app a person could open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    name: String,
    icon: Option<String>,
    exec: Exec,
    folder: Option<String>,
    /// The media types it opens.
    opens: Vec<String>,
}

impl Entry {
    /// The app that `text` describes, unless it is none, is hidden, needs a
    /// terminal, belongs to one desktop alone, or its program is not there.
    pub fn parse(text: &str, is_there: impl Fn(&str) -> bool) -> Option<Self> {
        let of = |key| Self::value(text, key);
        let is_on = |key| of(key).is_some_and(|value| value == "true");
        let is_app = of("Type")? == "Application"
            && !["Hidden", "NoDisplay", "Terminal"].into_iter().any(is_on)
            && of("OnlyShowIn").is_none()
            && of("TryExec").is_none_or(|program| is_there(&program));
        if !is_app {
            return None;
        }
        Some(Self {
            name: of("Name")?,
            icon: of("Icon").filter(|icon| !icon.is_empty()),
            exec: Exec::parse(&of("Exec")?)?,
            folder: of("Path").filter(|folder| !folder.is_empty()),
            opens: of("MimeType").map_or_else(Vec::new, |types| {
                let types = types.split(';').map(str::trim);
                let types = types.filter(|one| !one.is_empty());
                types.map(str::to_owned).collect()
            }),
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
            match (letter, letter == '\\') {
                (_, false) => out.push(letter),
                (_, true) => match letters.next() {
                    Some('s') => out.push(' '),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some(other) => out.push(other),
                    None => {}
                },
            }
        }
        out
    }

    /// The id of the entry at `path` below `folder`, where a folder's name
    /// and a dash stand for the folder.
    pub fn id(folder: &Path, path: &Path) -> Option<String> {
        let inner = path.strip_prefix(folder).ok()?.with_extension("");
        Some(inner.to_str()?.replace('/', "-"))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    pub fn opens(&self) -> &[String] {
        &self.opens
    }

    /// What starts it, to open `file` if there is one.
    pub fn words(&self, file: Option<&str>) -> Vec<String> {
        self.exec.words(file)
    }

    /// The folder it wants to start in.
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests;
