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
        let staged = Staged(repository);
        Ok(Self {
            changes: staged.changes()?,
            text: staged.text()?,
        })
    }

    /// The paths it touches, one per line, or why a person has to do this.
    #[must_use]
    pub fn outcome(&self) -> Outcome {
        let mut reasons: Vec<_> = self.changes.iter().filter_map(Self::refusal).collect();
        reasons.extend(self.size());
        reasons.extend(self.hidden());
        if reasons.is_empty() {
            let paths = self.changes.iter().map(|change| change.path.clone() + "\n");
            Outcome::Passed(paths.collect())
        } else {
            Outcome::Refused(reasons)
        }
    }

    fn refusal(change: &Change) -> Option<String> {
        let Change {
            path,
            before,
            after,
        } = change;
        let odd = |letter: char| letter.is_control() || matches!(letter, '`' | '\\' | '\u{FFFD}');
        if path
            .chars()
            .any(|letter| odd(letter) || Hidden::of(letter).is_some())
        {
            return Some("a file has a name with characters that no name here has".into());
        }
        if let Some(place) = Place::of(path) {
            return Some(format!("`{path}` is {}", place.name()));
        }
        match (before.as_str(), after.as_str()) {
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
