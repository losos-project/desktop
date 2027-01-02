//! The file an attestation comes in: GitHub's answer, or the copy of it on
//! the documentation site, which adds the certificates between the
//! signatures and the root.
use alloc::string::String;
use alloc::vec::Vec;

use serde::Deserialize;

use crate::bundle::Bundle;
use crate::refusal::Refusal;

#[derive(Debug, Deserialize)]
pub(crate) struct Document {
    #[serde(default)]
    attestations: Vec<Attestation>,
    /// In PEM. They are not trusted for being here.
    #[serde(default)]
    certificates: String,
}

#[derive(Debug, Deserialize)]
struct Attestation {
    bundle: Bundle,
}

impl Document {
    pub(crate) fn parse(text: &[u8]) -> Result<Self, Refusal> {
        serde_json::from_slice(text).map_err(|_| Refusal::Unreadable("format"))
    }

    pub(crate) fn bundles(&self) -> impl Iterator<Item = &Bundle> {
        self.attestations.iter().map(|one| &one.bundle)
    }

    pub(crate) fn certificates(&self) -> &str {
        &self.certificates
    }
}
