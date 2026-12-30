//! How an app in a list is downloaded: kept beside the list, so an install
//! uses what was checked and not what the screen shows.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Lead {
    /// Where the file is; for winget, nothing, and the package's own list of
    /// versions has it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// The digest the file must have, or the one winget's list of versions
    /// must have. Empty where the source gives none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
    /// Which version that is, for an Android app.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon_sha256: String,
    /// The digest of the certificate an Android app is signed with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signer: String,
}

/// One file to download for an install.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Part {
    pub url: String,
    pub sha256: Option<crate::digest::Digest>,
    pub size: Option<u64>,
    /// The certificate an Android app must be signed with, where it is known.
    pub signer: Option<crate::digest::Digest>,
}
