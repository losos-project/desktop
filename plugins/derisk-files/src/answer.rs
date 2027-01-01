//! The file that says which derisk the services start.

use crate::{Check, Machine, Refusal};
use losos_plugin::{Config, Log};

/// Where the answer goes, and how it is found.
pub struct Answer {
    path: Option<String>,
    check: Result<Check, Refusal>,
}

impl Answer {
    /// As the plugin's manifest has it.
    #[must_use]
    pub fn from_config() -> Self {
        Self::from_settings(Config::get)
    }

    /// As `setting` has it, which knows each setting by its name.
    #[must_use]
    pub fn from_settings(setting: impl Fn(&str) -> Option<String>) -> Self {
        Answer {
            path: setting("answer"),
            check: Check::from_settings(setting),
        }
    }

    /// Looks at the Flatpak and writes the answer. The one from before goes
    /// first, so that nothing that fails here leaves it in place.
    pub fn give(&self, machine: &impl Machine) {
        match self.found(machine) {
            Ok(files) => Log::info(&format!("derisk may start from {files}")),
            Err(why) => Log::info(&format!("derisk starts from the image: {why}")),
        }
    }

    /// The folder that the answer names now.
    ///
    /// # Errors
    /// Why there is no answer.
    pub fn found(&self, machine: &impl Machine) -> Result<String, Refusal> {
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| Refusal::Unset("answer".to_owned()))?;
        machine.remove(path)?;
        let files = self.check.as_ref().map_err(Clone::clone)?.files(machine)?;
        machine.write(path, &format!("{files}\n"))?;
        Ok(files)
    }
}
