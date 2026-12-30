//! How an app in a list is downloaded: kept beside the list, so an install
//! uses what was checked and not what the screen shows.

use serde::{Deserialize, Serialize};

use crate::digest::Digest;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Lead {
    /// Where the file is; for winget, nothing, and the package's own list of
    /// versions has it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    url: String,
    /// The digest the file must have, or the one winget's list of versions
    /// must have. Empty where the source gives none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    sha256: String,
    /// Which version that is, for an Android app.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    icon: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    icon_sha256: String,
    /// The digest of the certificate an Android app is signed with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    signer: String,
}

impl Lead {
    pub fn new(url: String, sha256: String) -> Self {
        Self {
            url,
            sha256,
            ..Self::default()
        }
    }

    /// An Android app's version, and the digest of its certificate.
    pub fn signed(self, version: String, signer: String) -> Self {
        Self {
            version,
            signer,
            ..self
        }
    }

    pub fn with_icon(self, icon: String, icon_sha256: String) -> Self {
        Self {
            icon,
            icon_sha256,
            ..self
        }
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// The certificate the app must be signed with, where it is known.
    pub fn signer(&self) -> Option<Digest> {
        Digest::hex(&self.signer)
    }

    /// Where its icon is, and the icon's digest.
    pub fn icon(self) -> Option<(String, String)> {
        (!self.icon.is_empty()).then_some((self.icon, self.icon_sha256))
    }

    pub fn part(&self) -> Part {
        Part::new(self.url.clone(), Digest::hex(&self.sha256)).signed(self.signer())
    }
}

/// One file to download for an install.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Part {
    url: String,
    sha256: Option<Digest>,
    size: Option<u64>,
    signer: Option<Digest>,
}

impl Part {
    pub fn new(url: String, sha256: Option<Digest>) -> Self {
        Self {
            url,
            sha256,
            size: None,
            signer: None,
        }
    }

    pub fn sized(self, size: Option<u64>) -> Self {
        Self { size, ..self }
    }

    /// The certificate an Android app must be signed with, where it is known.
    pub fn signed(self, signer: Option<Digest>) -> Self {
        Self { signer, ..self }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }

    /// Whether a file with this digest is the one that was meant.
    pub fn is(&self, digest: Digest) -> bool {
        self.sha256.is_none_or(|sha256| sha256 == digest)
    }

    pub fn signer(&self) -> Option<Digest> {
        self.signer
    }
}
