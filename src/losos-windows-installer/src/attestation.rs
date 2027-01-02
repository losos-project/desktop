//! GitHub's attestation of a release, which comes on top of its two
//! signatures (docs/releases.md, "Attestations").
use losos_attestation::Policy;
use miette::{IntoDiagnostic, Result, WrapErr, miette};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tracing::warn;

use crate::config;

/// What nixos/modules/windows-installer.nix writes of the OS's settings.
#[derive(Debug, Deserialize)]
struct Settings {
    roots: String,
    certificates: String,
    signer: String,
    kind: String,
    repository: String,
    manifest: String,
    addresses: Vec<String>,
}

/// The attestation a release has to have.
#[derive(Debug)]
pub struct Attestation {
    policy: Policy,
    manifest: String,
    addresses: Vec<String>,
}

impl Attestation {
    /// The name of a copy in a release's folder.
    pub(crate) const fn file_name() -> &'static str {
        "attestation.json"
    }

    /// What build.rs compiled in, or `None` in a build that asks for none.
    ///
    /// # Errors
    /// When it cannot be read.
    pub fn built_in() -> Result<Option<Self>> {
        config::ATTESTATION.map(Self::parse).transpose()
    }

    /// # Errors
    /// When `settings` is not what the OS writes, or has no certificate.
    pub fn parse(settings: &[u8]) -> Result<Self> {
        let settings: Settings = serde_json::from_slice(settings)
            .into_diagnostic()
            .wrap_err("this installer cannot read whose releases it may install")?;
        let Settings {
            roots,
            signer,
            kind,
            repository,
            ..
        } = &settings;
        let policy = Policy::new(roots, signer, kind, repository)
            .and_then(|policy| policy.with_certificates(&settings.certificates))
            .into_diagnostic()
            .wrap_err("this installer cannot read GitHub's certificates")?;
        Ok(Self {
            policy,
            manifest: settings.manifest,
            addresses: settings.addresses,
        })
    }

    /// Refuses `sums` unless an attestation that `fetch` gets from one of the
    /// addresses holds.
    ///
    /// # Errors
    /// When none does.
    pub fn check(&self, sums: &[u8], fetch: impl Fn(&str) -> Result<Vec<u8>>) -> Result<()> {
        let digest = Sha256::digest(sums)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .concat();
        for address in &self.addresses {
            let held = fetch(&address.replace("{digest}", &digest)).and_then(|document| {
                self.policy
                    .check(&document, &self.manifest, &digest)
                    .into_diagnostic()
            });
            match held {
                Ok(_) => return Ok(()),
                Err(why) => warn!("{why}"),
            }
        }
        Err(miette!(
            help = "A release that came out minutes ago may only need a little more time. Without a network, put the release's attestation.json beside its files.",
            "GitHub does not confirm that this release is LosOS Desktop's, so nothing was installed"
        ))
    }
}
