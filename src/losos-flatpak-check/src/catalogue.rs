//! Flatpak's own list of what a remote has.

use std::process::Command;

use miette::{IntoDiagnostic as _, Result, WrapErr as _, bail, miette};
use serde::{Deserialize, Serialize};

/// An app in a remote.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entry {
    pub remote: String,
    /// `app/<ID>/x86_64/<branch>`.
    pub name: String,
    pub commit: String,
    pub runtime: String,
    /// What it takes to download, without extra data.
    pub bytes: u64,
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
            bytes: Self::bytes(size).ok_or_else(|| miette!("the size of {name}: {size:?}"))?,
        })
    }

    /// Reads a size such as `1.2 GB`, which has a no-break space.
    fn bytes(size: &str) -> Option<u64> {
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
mod tests {
    use super::*;

    #[test]
    fn sizes_are_read_as_flatpak_prints_them() {
        assert_eq!(Entry::bytes("685.2\u{a0}MB"), Some(685_200_000));
        assert_eq!(Entry::bytes("1.2 GB"), Some(1_200_000_000));
        assert_eq!(Entry::bytes("512 bytes"), Some(512));
        assert_eq!(Entry::bytes("many"), None);
    }

    #[test]
    fn a_line_is_an_app() {
        let line =
            "app/io.mpv.Mpv/x86_64/stable\tab12\torg.freedesktop.Platform/x86_64/26.08\t21.5 MB";
        let entry = Entry::parse("flathub", line).unwrap();
        assert_eq!((entry.id(), entry.bytes), ("io.mpv.Mpv", 21_500_000));
        assert!(Entry::parse("flathub", "half a line").is_err());
    }
}
