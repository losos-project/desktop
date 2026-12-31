//! What a command in the container says to the computer, and is told.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, miette};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// A command, as it was typed.
#[derive(Debug, Deserialize, Serialize)]
pub struct Request {
    name: String,
    words: Vec<String>,
    /// The folder it was typed in, as the container knows it.
    folder: PathBuf,
    /// What says how its output is to look ([`Request::looks`]).
    variables: Vec<(String, String)>,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Reply {
    /// The program's exit status, as a shell has it.
    Ended(u8),
    /// It did not run, and why.
    Refused(String),
}

/// One line of JSON at a time.
pub struct Wire;

impl Request {
    /// Leaves out the variables that are none of the computer's business.
    pub fn new(
        name: &str,
        words: Vec<String>,
        folder: PathBuf,
        variables: impl Iterator<Item = (String, String)>,
    ) -> Self {
        Self {
            name: name.to_owned(),
            words,
            folder,
            variables: variables.filter(|(name, _)| Self::looks(name)).collect(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether the variable changes nothing but how output looks.
    pub fn looks(name: &str) -> bool {
        matches!(
            name,
            "TERM" | "COLORTERM" | "NO_COLOR" | "LANG" | "LANGUAGE" | "COLUMNS" | "LINES"
        ) || name.starts_with("LC_")
    }

    /// The variables that a program on the computer gets. Some name a file
    /// of translations, so none may have a path in it.
    pub fn harmless(&self) -> impl Iterator<Item = (&str, &str)> {
        let plain = |value: &str| {
            let fits = |c: char| c.is_ascii_alphanumeric() || "-_.:@+".contains(c);
            !value.contains("..") && value.chars().all(fits)
        };
        let all = self.variables.iter().map(|(n, v)| (n.as_str(), v.as_str()));
        all.filter(move |(name, value)| Self::looks(name) && plain(value))
    }
}

impl Wire {
    /// Far more than a command line has.
    const fn longest() -> u64 {
        1024 * 1024
    }

    pub fn write(mut to: &UnixStream, message: &impl Serialize) -> Result<()> {
        let mut line = serde_json::to_vec(message).into_diagnostic()?;
        line.push(b'\n');
        to.write_all(&line).into_diagnostic()
    }

    /// Reads one, and nothing that comes after it may matter.
    pub fn read<T: DeserializeOwned>(from: &UnixStream) -> Result<T> {
        let mut line = Vec::new();
        let mut from = BufReader::new(from.take(Self::longest()));
        from.read_until(b'\n', &mut line).into_diagnostic()?;
        if line.is_empty() {
            return Err(miette!("the other side ended"));
        }
        serde_json::from_slice(&line).into_diagnostic()
    }
}
