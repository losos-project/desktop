//! What the phone's log says of one app.

use std::collections::HashSet;

/// The log, as `logcat -v brief` writes it: `E/Tag     ( 1234): text`.
pub struct Log(String);

enum Kept {
    Lines = 40,
}

impl Log {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// Why `package` ended or shows nothing, what ended it first.
    pub fn about(&self, package: &str) -> Vec<String> {
        let started = format!(":{package}/");
        let own: HashSet<&str> = self
            .0
            .lines()
            .filter_map(|line| {
                let (process, _) = line.split_once("Start proc ")?.1.split_once(&started)?;
                Some(process)
            })
            .collect();
        // Android writes down any program's crash under a process of its own,
        // so also those of the phone's parts, which say nothing of the app.
        let crashes: HashSet<&str> = self
            .0
            .lines()
            .filter(|line| Self::is_crash(line) && line.contains(package))
            .filter_map(Self::process)
            .collect();
        let mut said: Vec<&str> = self
            .0
            .lines()
            .filter(|line| {
                let process = Self::process(line).unwrap_or_default();
                if Self::is_crash(line) {
                    return crashes.contains(process);
                }
                let error = line.starts_with("E/") || line.starts_with("F/");
                Self::is_end(line, package)
                    || error && (own.contains(process) || line.contains(package))
            })
            .collect();
        said.sort_by_key(|line| {
            !(Self::is_crash(line)
                || line.contains("AndroidRuntime")
                || Self::is_end(line, package))
        });
        let short = |line: &str| line.chars().take(300).collect();
        said.into_iter()
            .take(Kept::Lines as usize)
            .map(short)
            .collect()
    }

    fn is_crash(line: &str) -> bool {
        line.starts_with("F/DEBUG")
    }

    fn is_end(line: &str, package: &str) -> bool {
        line.contains(package) && line.contains(" has died")
    }

    fn process(line: &str) -> Option<&str> {
        let (_, rest) = line.split_once('(')?;
        Some(rest.split_once(')')?.0.trim())
    }
}

#[cfg(test)]
mod tests;
