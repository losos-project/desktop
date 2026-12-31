//! What the guest says of itself and its apps, and what greets it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub version: u32,
    /// The guest's own name for itself.
    pub name: String,
    /// "macOS 15.1" and the like.
    pub system: String,
    /// What someone still has to allow on the guest before its windows
    /// show or take input, in the guest's own words ("Screen Recording").
    /// Empty when nothing is missing.
    #[serde(default)]
    pub missing: Vec<String>,
    /// How the guest encodes video: "hardware" or "software".
    #[serde(default)]
    pub encoder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErrorMessage {
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppInfo {
    /// The guest's identifier for the app (a bundle identifier on macOS),
    /// which is how the host names it back in [`Launch`].
    pub id: String,
    pub name: String,
    /// A square PNG, base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The kinds of files it opens: media types, or endings such as `.docx`
    /// from a guest that has no media types.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    id: String,
    /// The vsock port here that the app's windows go to, for a guest that
    /// sends them with waypipe (`PureDarwin`) and not as pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    windows: Option<u32>,
    /// A file for it to open, by its path in the guest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

impl Launch {
    /// The app `id`, with a file of the guest's if there is one.
    #[must_use]
    pub fn new(id: &str, file: Option<&str>) -> Self {
        Self {
            id: id.to_owned(),
            windows: None,
            file: file.map(str::to_owned),
        }
    }

    #[must_use]
    pub fn with_windows_at(self, port: u32) -> Self {
        Self {
            windows: Some(port),
            ..self
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub const fn windows(&self) -> Option<u32> {
        self.windows
    }

    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }
}
