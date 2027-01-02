//! What GitHub says about a release: an in-toto statement.
use alloc::string::String;
use alloc::vec::Vec;

use serde::Deserialize;

use crate::refusal::Refusal;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Statement {
    predicate_type: String,
    subject: Vec<Subject>,
    #[serde(default)]
    predicate: Release,
}

/// A file of the release, or the commit its tag is at, which has no name.
#[derive(Debug, Deserialize)]
struct Subject {
    name: Option<String>,
    digest: Digest,
}

#[derive(Debug, Deserialize)]
struct Digest {
    sha256: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Release {
    repository_id: String,
    tag: String,
}

impl Statement {
    pub(crate) fn parse(text: &[u8]) -> Result<Self, Refusal> {
        serde_json::from_slice(text).map_err(|_| Refusal::Unreadable("statement"))
    }

    /// Whether this is about a release, in any version of the format.
    pub(crate) fn is_of(&self, kind: &str) -> bool {
        self.predicate_type.starts_with(kind)
    }

    /// The repository's number, which a new name does not change.
    pub(crate) fn repository(&self) -> &str {
        &self.predicate.repository_id
    }

    pub(crate) fn into_tag(self) -> String {
        self.predicate.tag
    }

    /// Whether the release has a file `name` with this SHA-256.
    pub(crate) fn names(&self, name: &str, sha256: &str) -> bool {
        self.subject.iter().any(|file| {
            file.name.as_deref() == Some(name) && file.digest.sha256.as_deref() == Some(sha256)
        })
    }
}
