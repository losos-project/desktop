//! Flatpak's settings for one remote, from `repo/config`.

/// Flatpak's settings file.
pub struct Remote<'text> {
    config: &'text str,
}

impl<'text> Remote<'text> {
    /// Reads the settings file's text.
    #[must_use]
    pub fn in_config(config: &'text str) -> Self {
        Remote { config }
    }

    /// Whether the signatures of the remote `name` are checked, if the file
    /// has such a remote. Flatpak checks them unless told otherwise. A second
    /// group of the same name is added to the first, so all count.
    #[must_use]
    pub fn is_checked(&self, name: &str) -> Option<bool> {
        let header = format!("[remote \"{name}\"]");
        let mut inside = false;
        let mut found = false;
        for line in self.config.lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line == header;
                found |= inside;
            } else if inside && !Self::leaves_the_check_on(line) {
                return Some(false);
            }
        }
        found.then_some(true)
    }

    fn leaves_the_check_on(line: &str) -> bool {
        line.split_once('=').is_none_or(|(key, value)| {
            key.trim_end() != "gpg-verify" || value.trim_start() == "true"
        })
    }
}
