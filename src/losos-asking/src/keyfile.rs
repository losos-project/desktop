//! Flatpak's metadata and overrides, and launchers: groups of `key=value`.

use std::path::Path;

/// One such file, read whole.
#[derive(Clone, Debug, Default)]
pub struct KeyFile(Vec<(String, String, String)>);

impl KeyFile {
    /// The file at `path`, or an empty one if it cannot be read.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(path).unwrap_or_default())
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut group = String::new();
        let mut entries = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                name.clone_into(&mut group);
            } else if let Some((key, value)) = line.split_once('=')
                && !line.starts_with('#')
            {
                entries.push((group.clone(), key.trim().into(), value.trim().into()));
            }
        }
        Self(entries)
    }

    #[must_use]
    pub fn get(&self, group: &str, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(g, k, _)| g == group && k == key)
            .map(|(_, _, value)| value.as_str())
    }

    /// A value that is a list, `a;b;`.
    #[must_use]
    pub fn list(&self, group: &str, key: &str) -> Vec<&str> {
        self.get(group, key)
            .unwrap_or_default()
            .split(';')
            .filter(|item| !item.is_empty())
            .collect()
    }
}
