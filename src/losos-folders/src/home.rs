//! The person's home: which of its folders an app may be shown, and which
//! of them are the music, the pictures and so on.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

pub struct Home {
    path: PathBuf,
    /// Flatpak's name for a folder, such as `xdg-music`, and where it is
    /// under the home.
    named: HashMap<String, PathBuf>,
}

impl Home {
    /// The home at `path`, whose `user-dirs.dirs` is in `config`.
    #[must_use]
    pub fn new(path: PathBuf, config: &Path) -> Self {
        let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
        let named = dirs.lines().filter_map(Self::named_folder).collect();
        Self { path, named }
    }

    /// `XDG_MUSIC_DIR="$HOME/Music"` as `xdg-music` and `Music`. One that is
    /// the home itself is how a person has none.
    fn named_folder(line: &str) -> Option<(String, PathBuf)> {
        let (key, value) = line.trim().split_once('=')?;
        let kind = key.strip_prefix("XDG_")?.strip_suffix("_DIR")?;
        let under = value
            .trim_matches('"')
            .strip_prefix("$HOME/")?
            .trim_end_matches('/');
        let kind = match kind {
            "PUBLICSHARE" => "public-share".to_owned(),
            other => other.to_lowercase(),
        };
        (!under.is_empty()).then(|| (format!("xdg-{kind}"), PathBuf::from(under)))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where Flatpak's `xdg-…` folder is under the home.
    pub(crate) fn named(&self, name: &str) -> Option<&Path> {
        self.named.get(name).map(PathBuf::as_path)
    }

    /// Every folder at the top of the home that is not hidden. A link counts
    /// only as one of the named folders.
    pub(crate) fn folders(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.path) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let name = PathBuf::from(entry.file_name());
                let kind = entry.file_type().ok()?;
                let is_named = || self.named.values().any(|folder| folder == &name);
                (kind.is_dir() || kind.is_symlink() && is_named()).then_some(name)
            })
            .filter(|name| self.real(name).is_some())
            .collect()
    }

    /// Where the folder `under` the home really is, if an app may have it:
    /// nothing hidden, nor the home itself or what it is in, by any link.
    pub(crate) fn real(&self, under: &Path) -> Option<PathBuf> {
        if !Self::is_open(under) {
            return None;
        }
        let home = self.path.canonicalize().ok()?;
        let real = self.path.join(under).canonicalize().ok()?;
        let fine = match real.strip_prefix(&home) {
            Ok(inside) => Self::is_open(inside),
            Err(_) => !home.starts_with(&real),
        };
        (fine && real.is_dir()).then_some(real)
    }

    /// Whether `under` names a folder, and none on the way is hidden.
    fn is_open(under: &Path) -> bool {
        under.components().next().is_some()
            && under.components().all(|part| match part {
                Component::Normal(name) => name.to_str().is_some_and(|name| !name.starts_with('.')),
                _ => false,
            })
    }
}
