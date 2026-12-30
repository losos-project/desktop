//! A package's name, which anyone may have chosen.

use std::{fs, os::fd::AsRawFd as _, path::Path};

use crate::kind::Kind;

/// A file's name that is fit to show, and to give a file in a guest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Name(String);

impl Name {
    /// How many characters of a name are shown.
    const fn most() -> usize {
        60
    }

    /// The name of an open file.
    pub fn of(file: &fs::File) -> Self {
        let path = fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()));
        let path = path.unwrap_or_default();
        Self::new(&path.file_name().unwrap_or_default().to_string_lossy())
    }

    /// Letters, digits and a few signs. Everything else is left out, such as
    /// what turns the direction of writing around and hides an ending.
    pub fn new(name: &str) -> Self {
        let plain: String = name
            .trim_end_matches(" (deleted)")
            .chars()
            .filter(|c| c.is_alphanumeric() || " ._-+()[],&'".contains(*c))
            .collect();
        let plain = plain.trim_start_matches(['.', '-', ' ']).trim_end();
        let count = plain.chars().count();
        if plain.is_empty() {
            Self("package".to_owned())
        } else if count <= Self::most() {
            Self(plain.to_owned())
        } else {
            // The ending says the most, so the middle goes.
            let half = Self::most() / 2;
            let start: String = plain.chars().take(half).collect();
            let end: String = plain.chars().skip(count - half).collect();
            Self(format!("{start}…{end}"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name with an ending that the guest opens `kind` by.
    pub fn for_guest(&self, kind: Kind) -> String {
        let name = self.0.replace('…', "_");
        let ending = Path::new(&name).extension().unwrap_or_default();
        let endings = kind.endings();
        match endings.first() {
            Some(first) if !endings.iter().any(|one| ending.eq_ignore_ascii_case(one)) => {
                format!("{name}.{first}")
            }
            _ => name,
        }
    }
}

#[cfg(test)]
mod tests;
