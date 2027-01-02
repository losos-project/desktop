//! The desktop theme, followed while the window is open.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mcsapi_theme::{Library, Theme};
use serde_json::Value;

use crate::published::Folder;

/// The theme derisk last published, read again whenever it changes.
#[derive(Default)]
pub struct ThemeWatch {
    checked: Option<Instant>,
    published: Option<Published>,
}

/// What derisk says of its theme in its file `theme.json` (published.rs).
#[derive(Clone, Debug, Eq, PartialEq)]
struct Published {
    /// A built-in theme's, or that of a file in derisk's theme library.
    id: String,
    light: bool,
    /// Whether the computer is without a touchscreen.
    compact: bool,
}

impl ThemeWatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// The theme derisk published, when it is not the one last returned;
    /// checked once a second, as derisk's own portal does. The first call
    /// answers with the dark theme when nothing is published.
    pub fn poll(&mut self) -> Option<Theme> {
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return None;
        }
        let first = self.checked.is_none();
        self.checked = Some(Instant::now());
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let published = runtime.and_then(|dir| Published::read(&dir));
        if published.is_none() || published == self.published {
            return first.then(Theme::dark);
        }
        self.published = published;
        self.published.as_ref().map(Published::theme)
    }
}

impl Published {
    /// What the session whose runtime directory is `runtime` published.
    fn read(runtime: &Path) -> Option<Self> {
        let text = Folder::places(runtime, "theme.json")
            .iter()
            .find_map(|file| std::fs::read_to_string(file).ok())?;
        Self::parse(&text)
    }

    /// Without a density, as an older derisk publishes it, every size has
    /// room for a finger.
    fn parse(text: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(text).ok()?;
        Some(Self {
            id: json["id"].as_str()?.to_owned(),
            light: json["scheme"] == "light",
            compact: json["density"] == "compact",
        })
    }

    /// The theme, or the built-in one as light or dark where its file is
    /// not: the files stay on the host, out of Danube's sandbox.
    fn theme(&self) -> Theme {
        let theme = Theme::builtin(&self.id)
            .or_else(|| {
                let loaded = Library::xdg("derisk").load(&self.id).ok();
                loaded.map(|loaded| loaded.theme)
            })
            .unwrap_or_else(|| {
                if self.light {
                    Theme::light()
                } else {
                    Theme::dark()
                }
            });
        if self.compact {
            theme.compact()
        } else {
            theme
        }
    }
}

#[cfg(test)]
mod tests;
