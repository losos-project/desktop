//! Which version of an app the virtual phone gets.

use serde::Deserialize;

use crate::lead::Lead;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    file: File,
    manifest: Manifest,
    /// `Beta`, for a version only people who asked for it get.
    #[serde(default)]
    release_channels: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    #[serde(default)]
    version_name: String,
    version_code: i64,
    #[serde(default)]
    signer: Option<Signers>,
    #[serde(default)]
    nativecode: Vec<String>,
    #[serde(default)]
    uses_sdk: Option<Sdk>,
}

#[derive(Deserialize)]
struct Signers {
    sha256: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sdk {
    #[serde(default)]
    min_sdk_version: u32,
}

/// What the guest runs, which nixos/pkgs/android-app-support.nix downloads.
enum Guest {
    Sdk = 37,
}

/// How well a version fits, the best last.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Fit {
    /// Code for ARM only, which the guest translates.
    Translated,
    Native,
}

impl Version {
    /// The newest one that runs without translation, or the newest that runs.
    pub fn best(versions: impl Iterator<Item = Self>) -> Option<Self> {
        versions
            .filter(|version| version.release_channels.is_empty())
            .filter_map(|version| Some((version.fit()?, version)))
            .max_by(|(a, x), (b, y)| {
                (a, x.manifest.version_code).cmp(&(b, y.manifest.version_code))
            })
            .map(|(_, version)| version)
    }

    /// What the maker calls it.
    pub fn name(&self) -> &str {
        &self.manifest.version_name
    }

    /// Where its file is, below the repository's address.
    pub fn path(&self) -> &str {
        &self.file.name
    }

    pub fn lead(&self, address: &str) -> Lead {
        Lead::new(
            format!("{address}{}", self.path()),
            self.file.sha256.clone(),
        )
        .signed(self.name().to_owned(), self.signer())
    }

    /// The digest of the certificate it is signed with, where there is one.
    fn signer(&self) -> String {
        match self
            .manifest
            .signer
            .as_ref()
            .map(|signers| &*signers.sha256)
        {
            Some([one]) => one.clone(),
            _ => String::new(),
        }
    }

    fn fit(&self) -> Option<Fit> {
        let needs = self.manifest.uses_sdk.as_ref();
        if needs.is_some_and(|sdk| sdk.min_sdk_version > Guest::Sdk as u32) {
            return None;
        }
        let code = &self.manifest.nativecode;
        let has = |name: &str| code.iter().any(|abi| abi == name);
        if code.is_empty() || has("x86_64") {
            Some(Fit::Native)
        } else if has("arm64-v8a") {
            Some(Fit::Translated)
        } else {
            None
        }
    }
}
