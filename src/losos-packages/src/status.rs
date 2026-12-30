//! What a guest's `status` prints, as far as it matters here.

use serde::Deserialize;

/// Where a guest is.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Unsupported,
    New,
    SettingUp,
    Failed,
    Off,
    Starting,
    Running,
}

/// The line of JSON.
#[derive(Clone, Debug, Deserialize)]
pub struct Status {
    state: State,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    system: String,
}

impl Status {
    pub const fn running() -> Self {
        Self {
            state: State::Running,
            detail: String::new(),
            system: String::new(),
        }
    }

    pub fn parse(line: &[u8]) -> Option<Self> {
        serde_json::from_slice(line).ok()
    }

    pub const fn state(&self) -> State {
        self.state
    }

    pub fn detail(self) -> String {
        self.detail
    }

    /// Whether `PureDarwin` runs in macOS's place.
    pub fn is_pure_darwin(&self) -> bool {
        self.system == "puredarwin"
    }
}
