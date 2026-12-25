//! Fetching the configured filter lists and compiling them for both
//! blockers: one domain list for the DNS forwarder, and WebKit content
//! blocker rule sets for Danube.
//!
//! The configuration is two files of one entry per line, `#` for comments:
//! `lists`, the URLs (or absolute paths) of the filter lists, and `allow`,
//! domains never to block. The OS writes them to /etc/losos-adblock from
//! `losos.adblock` (nixos/modules/adblock.nix); a person's own, in the state
//! directory (own.rs), add to them.

mod compile;
mod fetch;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use compile::{compile, read_source};
pub use fetch::update;

use crate::own::Own;

/// Where the configuration and the compiled output live.
#[derive(Clone, Debug)]
pub struct Paths {
    /// /etc/losos-adblock: what the OS configured.
    pub config: PathBuf,
    /// /var/lib/losos-adblock: downloads, local additions, compiled output.
    pub state: PathBuf,
}

impl Paths {
    /// The compiled domain list the forwarder reads.
    pub fn dns(&self) -> PathBuf {
        self.state.join("dns.list")
    }

    /// The WebKit rule sets, one JSON file each, and `index` naming them.
    pub fn webkit(&self) -> PathBuf {
        self.state.join("webkit")
    }

    fn downloads(&self) -> PathBuf {
        self.state.join("lists")
    }
}

/// The entries of the OS's file `name` and of the person's `own`.
fn entries(paths: &Paths, name: &str, own: Own) -> Vec<String> {
    let mut out = Vec::new();
    for file in [paths.config.join(name), own.file(paths)] {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if !line.is_empty() && !out.iter().any(|known| known == line) {
                out.push(line.to_owned());
            }
        }
    }
    out
}

/// A stable file name for a source: its host and path made safe, and a hash
/// so two URLs differing only in characters dropped here stay apart.
pub fn slug(source: &str) -> String {
    let trimmed = source
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches('/');
    let mut name: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    name.truncate(48);
    let name = name.trim_matches('-').to_owned();
    // FNV-1a: no dependency for a file name.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in source.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{name}-{:08x}", hash & 0xffff_ffff)
}

/// Writes `contents` to `path` so a reader never sees half of it.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("out")
    ));
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests;
