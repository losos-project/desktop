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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub id: String,
    /// The vsock port here that the app's windows go to, for a guest that
    /// sends them with waypipe (`PureDarwin`) and not as pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<u32>,
}
