//! What a person adds to the OS's exceptions, filter lists and encrypted
//! DNS servers: `losos-adblock allow|list|server` (docs/adblock.md).
//!
//! The files belong to the forwarder's user and everyone may read them. An
//! administrator changes them through losos-admin-call, which runs this
//! same command as that user (nixos/modules/adblock-own.nix).

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

use miette::{bail, miette, IntoDiagnostic, WrapErr};

use crate::lists::{self, Paths};
use crate::{encrypted, rules, Error, USAGE};

/// One of the files, by the word that names it on the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// Domains never to block.
    Allow,
    /// Filter lists.
    List,
    /// Encrypted DNS servers, below the mode.
    Server,
}

impl Own {
    fn from_word(word: &str) -> Option<Self> {
        match word {
            "allow" => Some(Self::Allow),
            "list" => Some(Self::List),
            "server" => Some(Self::Server),
            _ => None,
        }
    }

    /// Where the person's entries are. The lists' file is not called
    /// `lists`, as the OS's is, because the downloads' folder is.
    pub fn file(self, paths: &Paths) -> PathBuf {
        paths.state.join(match self {
            Self::Allow => "allow",
            Self::List => "own-lists",
            Self::Server => "encrypted-dns",
        })
    }

    /// `allow`, `list` or `server`, and what to do with it: nothing prints
    /// the person's entries, `add` and `remove` change them.
    pub fn run(paths: &Paths, words: &[String]) -> miette::Result<ExitCode> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let (own, change) = match words.as_slice() {
            [own, change @ ..] => (Self::from_word(own), change),
            [] => (None, &[][..]),
        };
        let own = own.ok_or_else(|| miette!(USAGE))?;
        let file = own.file(paths);
        let text = fs::read_to_string(&file).unwrap_or_default();
        if change.is_empty() {
            for entry in own.entries(&text) {
                println!("{entry}{}", own.note(paths, entry));
            }
            return Ok(ExitCode::SUCCESS);
        }
        // Before anyone is asked for a password.
        let text = own.changed(&text, change)?;
        let owner = fs::metadata(&paths.state).map(|m| m.uid());
        if owner.into_diagnostic()? != fs::metadata("/proc/self").into_diagnostic()?.uid() {
            let status = Command::new("losos-admin-call")
                .args(["call", "losos-adblock"])
                .args(&words)
                // It reads its input to the end, which a terminal never gives.
                .stdin(Stdio::null())
                .status()
                .into_diagnostic()
                .wrap_err("cannot run losos-admin-call")?;
            return Ok(ExitCode::from(u8::from(!status.success())));
        }
        lists::write_atomic(&file, text.as_bytes()).map_err(|e| Error::Write(file, e))?;
        Ok(ExitCode::SUCCESS)
    }

    /// `text`, the file, after `add` or `remove`.
    fn changed(self, text: &str, change: &[&str]) -> miette::Result<String> {
        let (added, entry) = match change {
            ["add", entry @ ..] => (true, self.checked(entry)?),
            ["remove", entry] => (false, (*entry).to_owned()),
            _ => {
                bail!(USAGE);
            }
        };
        let known = self.entries(text).any(|line| self.same(line, &entry));
        if !added && !known {
            bail!("{entry} is not one you added");
        }
        let mut lines: Vec<&str> = text
            .lines()
            .filter(|line| !self.entries(line).any(|line| self.same(line, &entry)))
            .collect();
        if added {
            lines.push(&entry);
        }
        Ok(lines.iter().flat_map(|line| [line, "\n"]).collect())
    }

    /// An entry as the file keeps it: one line, which a `#` would cut short.
    fn checked(self, words: &[&str]) -> miette::Result<String> {
        let entry = words.join(" ");
        if entry.contains(['#', '\n', '\r']) {
            bail!("{entry:?} is not one line without a #");
        }
        match self {
            Self::Allow => rules::domain(&entry)
                .ok_or_else(|| miette!("{entry:?} is not a domain name such as shop.example.com")),
            // Not a file: the update unit cannot see a person's folders.
            Self::List => match entry.strip_prefix("https://") {
                Some(rest) if !rest.is_empty() && !rest.contains(char::is_whitespace) => Ok(entry),
                _ => Err(miette!("{entry:?} is not a list's https:// address")),
            },
            Self::Server => encrypted::parse_line(&entry)
                .map(|_| entry)
                .into_diagnostic(),
        }
    }

    /// The entries in `text`, without comments and encrypted DNS's mode.
    fn entries(self, text: &str) -> impl Iterator<Item = &str> {
        text.lines()
            .map(|line| line.split('#').next().unwrap_or_default().trim())
            .filter(move |line| match self {
                Self::Server => line.contains("://"),
                Self::Allow | Self::List => !line.is_empty(),
            })
    }

    /// Whether two entries name the same thing. A server is its URL, so
    /// adding one again replaces its addresses.
    fn same(self, one: &str, other: &str) -> bool {
        match self {
            Self::Allow => one.eq_ignore_ascii_case(other.trim_end_matches('.')),
            Self::List => one == other,
            Self::Server => one.split_whitespace().next() == other.split_whitespace().next(),
        }
    }

    /// What to say beside an entry that is not in use yet.
    fn note(self, paths: &Paths, entry: &str) -> &'static str {
        if self == Self::List && lists::read_source(paths, entry).is_none() {
            " (not downloaded)"
        } else {
            ""
        }
    }
}

#[cfg(test)]
mod tests;
