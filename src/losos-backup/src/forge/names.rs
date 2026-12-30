//! The names repositories get in LosOS Repos.

use std::collections::{BTreeMap, BTreeSet};

/// A Forgejo repository name for `rel`, not among `taken`: the
/// repository's directory name, or its whole path when that name is taken,
/// in the characters Forgejo allows.
#[must_use]
pub fn repo_name(rel: &str, taken: &BTreeSet<String>) -> String {
    let clean = |s: &str| {
        let s: String = s
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let s = s.trim_matches(|c| c == '.' || c == '-').to_owned();
        let s = s.strip_suffix(".git").unwrap_or(&s).to_owned();
        let s: String = s.chars().take(90).collect();
        if s.is_empty() {
            "home".to_owned()
        } else {
            s
        }
    };
    let last = rel.rsplit('/').next().unwrap_or(rel);
    let mut candidates = vec![clean(last), clean(&rel.replace('/', "-"))];
    candidates.dedup();
    for candidate in &candidates {
        if !taken.contains(candidate) {
            return candidate.clone();
        }
    }
    let base = candidates.last().cloned().unwrap_or_default();
    // One more number than there are names taken, so one of them is free.
    (2..=taken.len() + 2)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !taken.contains(c))
        .unwrap_or(base)
}

/// The names repositories got, kept so a repository keeps its name.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Names {
    /// The box and account they are for; another starts the list over.
    pub owner: String,
    /// Each repository's path relative to the home, and its name.
    pub names: BTreeMap<String, String>,
    /// The configs' repository's name, or empty until it has one.
    pub config: String,
}

impl Names {
    fn taken(&self) -> BTreeSet<String> {
        let mut taken: BTreeSet<String> = self.names.values().cloned().collect();
        if !self.config.is_empty() {
            taken.insert(self.config.clone());
        }
        taken
    }

    /// The name for `rel`, given one if it has none yet.
    pub fn name(&mut self, rel: &str) -> String {
        if let Some(name) = self.names.get(rel) {
            return name.clone();
        }
        let name = repo_name(rel, &self.taken());
        self.names.insert(rel.to_owned(), name.clone());
        name
    }

    /// The configs' repository's name, `<host>-config`, given it if it has
    /// none yet.
    pub fn config(&mut self, host: &str) -> String {
        if self.config.is_empty() {
            self.config = repo_name(&format!("{host}-config"), &self.taken());
        }
        self.config.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_repositories_after_their_directory() {
        let mut names = Names::default();
        assert_eq!(names.name("src/losos-desktop"), "losos-desktop");
        assert_eq!(names.name("work/losos-desktop"), "work-losos-desktop");
        assert_eq!(names.name("src/losos-desktop"), "losos-desktop");
        assert_eq!(names.name("backups/dotfiles.git"), "dotfiles");
        assert_eq!(names.name("Projekty/čaj a káva"), "aj-a-k-va");
        assert_eq!(names.name(".config/nvim"), "nvim");
        assert_eq!(names.name(".local/nvim"), "local-nvim");
        assert_eq!(names.name("x/.local/nvim"), "x-.local-nvim");
    }

    #[test]
    fn takes_a_number_when_both_names_are_taken() {
        let taken: BTreeSet<String> = ["a".into(), "b-a".into()].into();
        assert_eq!(repo_name("b/a", &taken), "b-a-2");
    }
}
