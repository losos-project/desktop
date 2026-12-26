//! Which release to install, and getting its files.
//!
//! A release is what CI publishes to the channel and what systemd-sysupdate
//! reads (docs/releases.md): a `SHA256SUMS` signed by `SHA256SUMS.gpg`, and
//! the files it lists. Three of them make an install: the UKI and the two
//! halves of a `/usr` slot, whose names carry the partition UUIDs the UKI
//! looks for (`<id>_<version>_<type>_<uuid>.raw.xz`). The names are matched
//! here the way update.nix's `MatchPattern=` matches them, so this program
//! installs exactly what an update would.
//!
//! The signatures are checked against the keys the OS itself updates with,
//! compiled in ([`crate::signature`]), before any file is trusted; each file
//! is then checked against its line. Downloads go through Windows' own `curl.exe`, which uses
//! the system's certificate store and resumes a broken download.
use uuid::uuid;

use crate::guid::Guid;

mod download;
mod source;
mod sums;

pub use source::{Source, index_urls};
pub use sums::{newest, parse_sums, sha256_file, version_cmp};

/// The per-architecture names update.nix matches, from options.nix's table.
#[derive(Debug, Clone, Copy)]
pub struct Arch {
    pub name: &'static str,
    pub usr: &'static str,
    pub usr_type: Guid,
    pub verity: &'static str,
    pub verity_type: Guid,
    /// Root, which first boot makes: only `--uninstall` needs to know it.
    pub root_type: Guid,
    /// The EFI machine type Limine's file on the ESP is named after.
    pub efi: &'static str,
}

/// `x86_64`, the only one releases are built for.
pub const X86_64: Arch = Arch {
    name: "x86_64",
    usr: "usr-x86-64",
    usr_type: uuid!("8484680c-9521-48c6-9c11-b0720656f69e"),
    verity: "usr-x86-64-verity",
    verity_type: uuid!("77ff5f63-e7b6-4633-acf4-1565b864c0e6"),
    root_type: uuid!("4f68bce3-e8cd-4db1-96e7-fbcaf984b709"),
    efi: "x64",
};

impl Arch {
    #[must_use]
    pub fn named(name: &str) -> Option<Arch> {
        (name == X86_64.name).then_some(X86_64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub file: File,
    /// The partition's UUID, which the UKI finds `/usr` by.
    pub uuid: Guid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub uki: File,
    pub usr: Slot,
    pub verity: Slot,
}

impl Release {
    /// The partition label sysupdate reads a slot's version from, as
    /// image.nix writes it.
    #[must_use]
    pub fn label(&self, id: &str) -> String {
        format!("{id}_{}", self.version)
    }

    /// The UKI's name in `/EFI/Linux`: the image's own, uncounted form
    /// (boot.nix says why the first kernel carries no boot counter).
    #[must_use]
    pub fn uki_name(&self, id: &str) -> String {
        format!("{id}_{}.efi", self.version)
    }

    #[must_use]
    pub fn files(&self) -> [&File; 3] {
        [&self.uki, &self.verity.file, &self.usr.file]
    }
}
