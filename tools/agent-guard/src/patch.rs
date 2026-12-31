//! What an agent made, before a job that can push takes it.

use crate::changes::{Change, Staged};
use crate::letters::Hidden;
use crate::outcome::Outcome;
use crate::place::Place;

/// A patch, staged in a repository and not committed.
#[derive(Debug)]
pub struct Patch {
    changes: Vec<Change>,
    text: String,
    only: Vec<String>,
    merging: Option<Vec<String>>,
}

/// More than a person reads with care.
enum Most {
    Files = 20,
    Lines = 600,
}

impl Patch {
    /// The patch that is staged in `repository`.
    ///
    /// # Errors
    /// When git cannot read it.
    pub fn staged(repository: &str) -> Result<Self, String> {
        let staged = Staged::of(repository);
        Ok(Self {
            changes: staged.changes()?,
            text: staged.text()?,
            only: Vec::new(),
            merging: None,
        })
    }

    /// The same, for a task that is about these folders alone. Naming one
    /// that only people change lets the agent work there. A `!` before a path
    /// keeps it out.
    #[must_use]
    pub fn within(self, only: &[&str]) -> Self {
        let only = only.iter().map(|&folder| folder.to_owned()).collect();
        Self { only, ..self }
    }

    /// The same, for the end of a merge, where `Merge` looked at these files
    /// itself.
    #[must_use]
    pub fn merging(self, looked_at: Vec<String>) -> Self {
        let merging = Some(looked_at);
        Self { merging, ..self }
    }

    /// The paths it touches, one per line, or why a person has to do this.
    #[must_use]
    pub fn outcome(&self) -> Outcome {
        let changes = self.changes.iter();
        let mut reasons: Vec<_> = changes.filter_map(|change| self.refusal(change)).collect();
        reasons.extend(self.size());
        reasons.extend(self.hidden());
        if reasons.is_empty() {
            let paths = self
                .changes
                .iter()
                .map(|change| change.path().to_owned() + "\n");
            Outcome::Passed(paths.collect())
        } else {
            Outcome::Refused(reasons)
        }
    }

    fn refusal(&self, change: &Change) -> Option<String> {
        let path = change.path();
        let odd = |letter: char| letter.is_control() || matches!(letter, '`' | '\\' | '\u{FFFD}');
        if path
            .chars()
            .any(|letter| odd(letter) || Hidden::of(letter).is_some())
        {
            return Some("a file has a name with characters that no name here has".into());
        }
        let mut kept_out = self
            .only
            .iter()
            .filter_map(|folder| folder.strip_prefix('!'));
        if kept_out.any(|folder| path.starts_with(folder)) {
            return Some(format!("`{path}` is what only people change in this task"));
        }
        let folder = self.only.iter().find(|folder| path.starts_with(*folder));
        if folder.is_none() && !self.only.is_empty() {
            return Some(format!("`{path}` is not what the task is about"));
        }
        let looked_at = self.merging.iter().flatten().any(|file| file == path);
        if let Some(place) = Place::of(path)
            && !looked_at
            && folder.is_none_or(|folder| Place::of(folder).is_none())
        {
            return Some(format!("`{path}` is {}", place.name()));
        }
        match change.kinds() {
            (_, "100644" | "000000") | ("100755", "100755") => None,
            (_, "100755") => Some(format!("`{path}` would become a program")),
            (_, "120000") => Some(format!("`{path}` would be a link")),
            _ => Some(format!("`{path}` would be neither a file nor a folder")),
        }
    }

    fn lines(&self) -> impl Iterator<Item = &str> {
        let lines = self.text.lines();
        lines.filter(|line| {
            line.starts_with(['+', '-']) && !line.starts_with("+++ ") && !line.starts_with("--- ")
        })
    }

    fn size(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        let files = self.changes.len();
        if files > Most::Files as usize {
            reasons.push(format!(
                "it changes {files} files, and {} is the most",
                Most::Files as usize
            ));
        }
        let lines = self.lines().count();
        if lines > Most::Lines as usize {
            reasons.push(format!(
                "it changes {lines} lines, and {} is the most",
                Most::Lines as usize
            ));
        }
        if self
            .text
            .lines()
            .any(|line| line.starts_with("Binary files "))
        {
            reasons.push("it has a file that is not text".into());
        }
        reasons
    }

    /// Code that is not what it looks like: a direction mark shows a line in
    /// another order, and other hidden characters make two names look alike.
    fn hidden(&self) -> Option<String> {
        let mut added = self.lines().filter(|line| line.starts_with('+'));
        let hidden = |letter| Hidden::of(letter).is_some();
        added
            .any(|line| line.chars().any(hidden))
            .then(|| "it adds characters that no screen shows".into())
    }
}
