//! Which app was opened.

use serde::{Deserialize, Serialize};

/// Exactly which app was opened, so that a result says nothing of another
/// version.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct App {
    id: String,
    version: String,
    commit: String,
    runtime: String,
    megabytes: u64,
}

impl App {
    /// One that nothing but its ID is known of.
    #[must_use]
    pub fn named(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            ..Self::default()
        }
    }

    /// One of Flathub's, as Flatpak describes it.
    #[must_use]
    pub fn of_flathub(
        id: &str,
        version: &str,
        commit: &str,
        runtime: &str,
        megabytes: u64,
    ) -> Self {
        Self {
            id: id.to_owned(),
            version: version.to_owned(),
            commit: commit.to_owned(),
            runtime: runtime.to_owned(),
            megabytes,
        }
    }

    /// One of another system's packages.
    #[must_use]
    pub fn of_system(id: &str, version: &str, system: &str) -> Self {
        Self {
            version: version.to_owned(),
            runtime: system.to_owned(),
            ..Self::named(id)
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    /// Whether its ID is one that Flatpak or a system's packages would have.
    #[must_use]
    pub fn is_named(&self) -> bool {
        let letter = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+');
        self.id.len() < 256 && self.id.contains('.') && self.id.chars().all(letter)
    }
}

#[cfg(test)]
mod tests;
