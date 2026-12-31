//! Whether the person asked to be counted.

/// The switch on the Privacy page of Settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choice {
    /// `privacy.ping = true` is in the settings.
    Count,
    /// Anything else. The older `privacy.usage_ping` is not looked at: it was
    /// on for everyone, so it says nothing about what anyone wants.
    Leave,
}

impl Choice {
    /// The choice in the text of derisk's `settings.conf`, whose last line on
    /// a setting is the one that holds.
    #[must_use]
    pub fn of(settings: &str) -> Self {
        let value = settings.lines().rev().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == "privacy.ping").then(|| value.trim())
        });
        match value {
            Some("true") => Self::Count,
            _ => Self::Leave,
        }
    }
}

#[cfg(test)]
mod tests;
