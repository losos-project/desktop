//! Why a release was not taken.
use core::error::Error;
use core::fmt;

/// What is wrong with a release's attestation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// There is none for this manifest.
    Missing,
    /// The part named cannot be read.
    Unreadable(&'static str),
    /// Its time is not vouched for by a certificate of the pinned root.
    Time,
    /// It is not signed by who signs GitHub's releases.
    Signer,
    /// It is signed, but says something else than that this is a release.
    Kind,
    /// It is about another repository's release.
    Repository,
    /// It names no manifest with this hash.
    Manifest,
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Missing => "GitHub has no attestation of this release",
            Self::Unreadable(part) => {
                return write!(
                    out,
                    "the release's attestation has a {part} that cannot be read"
                );
            }
            Self::Time => "the time in the release's attestation is not GitHub's",
            Self::Signer => "the release's attestation is not signed by GitHub",
            Self::Kind => "the attestation is not one of a release",
            Self::Repository => "the attestation is of another repository's release",
            Self::Manifest => "the attestation does not name this release's files",
        })
    }
}

impl Error for Refusal {}
