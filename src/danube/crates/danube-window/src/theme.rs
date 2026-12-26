//! The desktop theme, followed while the window is open.

use std::time::{Duration, Instant};

use mcsapi_theme::{Library, Theme};

/// The theme derisk last published, read again whenever it changes.
pub struct ThemeWatch {
    checked: Option<Instant>,
    id: Option<String>,
}

impl ThemeWatch {
    pub fn new() -> Self {
        Self {
            checked: None,
            id: None,
        }
    }

    /// The theme derisk published (`$XDG_RUNTIME_DIR/derisk/theme.json`,
    /// whose `id` names a built-in theme or a file in derisk's theme
    /// library), when it is not the one last returned; checked once a
    /// second, as derisk's own portal does. The first call answers with
    /// the dark theme when nothing is published.
    pub fn poll(&mut self) -> Option<Theme> {
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return None;
        }
        let first = self.checked.is_none();
        self.checked = Some(Instant::now());
        let published = Self::published();
        if published == self.id {
            return first.then(Theme::dark);
        }
        let id = published?;
        let theme = Theme::builtin(&id).or_else(|| {
            Library::xdg("derisk")
                .load(&id)
                .ok()
                .map(|loaded| loaded.theme)
        });
        self.id = Some(id);
        theme.or_else(|| first.then(Theme::dark))
    }

    /// The theme's `id` in derisk's runtime directory.
    fn published() -> Option<String> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
        let text =
            std::fs::read_to_string(std::path::Path::new(&dir).join("derisk/theme.json")).ok()?;
        let json: serde_json::Value = serde_json::from_str(&text).ok()?;
        json["id"].as_str().map(str::to_owned)
    }
}

impl Default for ThemeWatch {
    fn default() -> Self {
        Self::new()
    }
}
