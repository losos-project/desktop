//! The rules of every list together, and the verdict on a name.

use std::collections::HashSet;

use super::{parse_line, Rule};

/// Every name the lists block, and every name they, or the administrator,
/// exempt.
#[derive(Clone, Debug, Default)]
pub struct Blocklist {
    /// Blocked with their subdomains.
    trees: HashSet<String>,
    /// Blocked by exact name only (hosts files, bare domains).
    names: HashSet<String>,
    /// Never blocked, with their subdomains.
    allowed: HashSet<String>,
    /// Never blocked by exact name; their subdomains still can be.
    allowed_names: HashSet<String>,
}

/// Why a name is blocked or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Blocked by a rule for this name, or a parent.
    Blocked(String),
    /// A rule would block it, but this name, or a parent, is exempt.
    Allowed(String),
    /// No rule mentions it.
    Unlisted,
}

impl Blocklist {
    /// Adds one rule.
    pub fn add(&mut self, rule: Rule) {
        let (set, name) = match rule {
            Rule::Block { name, subdomains } if subdomains => (&mut self.trees, name),
            Rule::Block { name, .. } => (&mut self.names, name),
            Rule::Allow { name, subdomains } if subdomains => (&mut self.allowed, name),
            Rule::Allow { name, .. } => (&mut self.allowed_names, name),
        };
        set.insert(name);
    }

    /// Adds every rule in a list's text.
    pub fn add_list(&mut self, text: &str) {
        for rule in text.lines().filter_map(parse_line) {
            self.add(rule);
        }
    }

    /// How many names it blocks.
    pub fn len(&self) -> usize {
        self.trees.len() + self.names.len()
    }

    /// Whether `name` is blocked. An exemption for the name or any parent
    /// wins over a block: lists add `@@` rules for sites their own block
    /// rules break, and an administrator's allowed domain is meant to work.
    pub fn verdict(&self, name: &str) -> Verdict {
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        let mut blocked = None;
        let mut suffix = name.as_str();
        loop {
            let exact = suffix == name;
            if self.allowed.contains(suffix) || (exact && self.allowed_names.contains(suffix)) {
                return Verdict::Allowed(suffix.to_owned());
            }
            if blocked.is_none()
                && (self.trees.contains(suffix) || (exact && self.names.contains(suffix)))
            {
                blocked = Some(suffix.to_owned());
            }
            match suffix.split_once('.') {
                Some((_, parent)) => suffix = parent,
                None => break,
            }
        }
        blocked.map_or(Verdict::Unlisted, Verdict::Blocked)
    }

    /// Writes the blocklist in the form [`Blocklist::read`] takes: one rule
    /// per line, `||name^` for a tree, the bare name for an exact one, and
    /// the same behind `@@` for an exemption (`|https://name^` for an exact
    /// one, which a bare name cannot say there), so the compiled file is itself a valid
    /// filter list a person can read.
    pub fn write(&self) -> String {
        let mut lines: Vec<String> = Vec::with_capacity(self.len());
        lines.extend(self.trees.iter().map(|n| format!("||{n}^")));
        lines.extend(self.names.iter().cloned());
        lines.extend(self.allowed.iter().map(|n| format!("@@||{n}^")));
        lines.extend(
            self.allowed_names
                .iter()
                .map(|n| format!("@@|https://{n}^")),
        );
        lines.sort_unstable();
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }

    /// Reads what [`Blocklist::write`] wrote.
    pub fn read(text: &str) -> Self {
        let mut list = Self::default();
        list.add_list(text);
        list
    }
}
