//! Flatpak's own list of what a remote has.

use std::process::Command;

use miette::{IntoDiagnostic as _, Result, WrapErr as _, bail, miette};
use serde::{Deserialize, Serialize};

/// An app in a remote.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entry {
    remote: String,
    /// `app/<ID>/x86_64/<branch>`.
    name: String,
    commit: String,
    runtime: String,
    /// What it takes to download, without extra data.
    bytes: u64,
}

impl Entry {
    /// Every app of a remote.
    pub fn all(remote: &str) -> Result<Vec<Self>> {
        let columns = "--columns=ref,commit:f,runtime,download-size";
        let list = Flatpak::run(&[
            "remote-ls",
            "--system",
            "--app",
            "--arch=x86_64",
            columns,
            remote,
        ])?;
        let entries: Vec<Self> = list
            .lines()
            .map(|line| Self::parse(remote, line))
            .collect::<Result<_>>()?;
        if entries.is_empty() {
            bail!("{remote} lists no apps");
        }
        Ok(entries)
    }

    fn parse(remote: &str, line: &str) -> Result<Self> {
        let [name, commit, runtime, size] = line.split('\t').collect::<Vec<_>>()[..] else {
            bail!("flatpak printed {line:?}");
        };
        Ok(Self {
            remote: remote.to_owned(),
            name: name.to_owned(),
            commit: commit.to_owned(),
            runtime: runtime.to_owned(),
            bytes: Self::size(size).ok_or_else(|| miette!("the size of {name}: {size:?}"))?,
        })
    }

    /// Reads a size such as `1.2 GB`, which has a no-break space.
    fn size(size: &str) -> Option<u64> {
        let (number, unit) = size.trim().split_once(char::is_whitespace)?;
        let zeros = match unit.trim() {
            "bytes" | "byte" => 0,
            "kB" => 3,
            "MB" => 6,
            "GB" => 9,
            _ => return None,
        };
        let (whole, part) = number.split_once('.').unwrap_or((number, ""));
        let scaled =
            |digits: &str, zeros: u32| Some(digits.parse::<u64>().ok()? * 10_u64.pow(zeros));
        let part = match u32::try_from(part.len()).ok()? {
            0 => 0,
            len if len <= zeros => scaled(part, zeros - len)?,
            _ => 0,
        };
        Some(scaled(whole, zeros)? + part)
    }

    /// The remote it is in.
    pub fn remote(&self) -> &str {
        &self.remote
    }

    /// `app/<ID>/x86_64/<branch>`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The version the remote has.
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// The runtime it needs.
    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    /// What it takes to download, without extra data.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The app's ID.
    pub fn id(&self) -> &str {
        self.name.split('/').nth(1).unwrap_or(&self.name)
    }
}

/// The `flatpak` program.
pub struct Flatpak;

impl Flatpak {
    /// Runs it and gives what it prints.
    pub fn run(args: &[&str]) -> Result<String> {
        let out = Command::new("flatpak")
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .output()
            .into_diagnostic()
            .wrap_err("running flatpak")?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            bail!("flatpak {}: {}", args.join(" "), said.trim());
        }
        String::from_utf8(out.stdout).into_diagnostic()
    }
}

#[cfg(test)]
mod tests;
