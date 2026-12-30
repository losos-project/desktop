//! What the system sets (nixos/modules/terminal-container.nix).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result, miette};
use serde::Deserialize;

use crate::rules::Program;

/// How much of the person's home the terminal has.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Shared {
    /// Every folder in it that is not hidden. Its hidden ones are its own.
    Folders,
    /// Nothing: its home is its own.
    None,
    /// All of it.
    All,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    shared: Shared,
    /// The hidden files and folders it gets a copy of, once.
    settings: Vec<PathBuf>,
    /// The folder of the programs this one starts ([`crate::tool::Tool`]).
    tools: PathBuf,
    /// What runs outside of the container, by its name.
    programs: BTreeMap<String, Program>,
    /// The portal backend whose dialog asks the person.
    backend: String,
}

impl Config {
    pub const fn shared(&self) -> Shared {
        self.shared
    }

    pub fn settings(&self) -> &[PathBuf] {
        &self.settings
    }

    pub fn tools(&self) -> &Path {
        &self.tools
    }

    pub const fn programs(&self) -> &BTreeMap<String, Program> {
        &self.programs
    }

    pub fn backend(&self) -> &str {
        &self.backend
    }

    /// The variable that has the file's path.
    pub const fn variable() -> &'static str {
        "LOSOS_TERMINAL_CONFIG"
    }

    pub fn read() -> Result<Self> {
        let path = std::env::var_os(Self::variable())
            .map(PathBuf::from)
            .ok_or_else(|| miette!("{} is not set", Self::variable()))?;
        let text = std::fs::read(&path)
            .into_diagnostic()
            .wrap_err_with(|| format!("reading {}", path.display()))?;
        serde_json::from_slice(&text)
            .into_diagnostic()
            .wrap_err_with(|| path.display().to_string())
    }
}
