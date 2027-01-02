//! A real release's attestation and what it is checked against.

#[derive(Clone, Copy)]
pub(super) enum Real {
    Root,
    Certificates,
    Attestation,
    Signer,
    Kind,
    Repository,
    Manifest,
    Sha256,
}

impl Real {
    pub(super) fn text(self) -> &'static str {
        match self {
            Self::Root => include_str!("../../tests/data/root.crt"),
            Self::Certificates => include_str!("../../tests/data/certificates.crt"),
            Self::Attestation => include_str!("../../tests/data/attestation.json"),
            Self::Signer => "https://dotcom.releases.github.com",
            Self::Kind => "https://in-toto.io/attestation/release/",
            Self::Repository => "1375977113",
            Self::Manifest => "SHA256SUMS-x86_64",
            Self::Sha256 => "16ab4cdc71113ccc7cbad2e02a9861b21baf6464e03df14769738cc452dba426",
        }
    }
}
