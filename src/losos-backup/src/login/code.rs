//! The code and the link the person approves in their browser.

use serde::Deserialize;
use serde_json::{json, Value};

/// What the person is asked to do in their browser.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DeviceCode {
    /// Kept here, never shown: what the polls present.
    pub device_code: String,
    /// The code to type, which the link below already carries.
    pub user_code: String,
    /// LosOS Login's page for codes.
    pub verification_uri: String,
    /// That page with the code in it, when the box gives one.
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    /// Seconds between polls.
    #[serde(default = "five")]
    pub interval: u64,
    /// Seconds the code is good for.
    #[serde(default = "ten_minutes")]
    pub expires_in: u64,
}

fn five() -> u64 {
    5
}

fn ten_minutes() -> u64 {
    600
}

impl DeviceCode {
    /// The link to open: with the code in it, when the box gives one.
    #[must_use]
    pub fn link(&self) -> &str {
        self.verification_uri_complete
            .as_deref()
            .unwrap_or(&self.verification_uri)
    }

    /// The one line Settings reads to show the step, as JSON.
    #[must_use]
    pub fn prompt(&self) -> Value {
        json!({
            "link": self.link(),
            "page": self.verification_uri,
            "code": self.user_code,
            "expiresIn": self.expires_in,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_device_code() {
        let code: DeviceCode = serde_json::from_str(
            r#"{"device_code":"authelia_dc_x","user_code":"RDQXQRJZ",
                "verification_uri":"https://mattbox.local/auth/consent/openid/device-authorization",
                "verification_uri_complete":"https://mattbox.local/auth/consent/openid/device-authorization?user_code=RDQXQRJZ",
                "expires_in":300}"#,
        )
        .unwrap();
        assert!(code.link().ends_with("?user_code=RDQXQRJZ"));
        assert_eq!(code.interval, 5);
        let prompt = code.prompt();
        assert_eq!(prompt["code"], "RDQXQRJZ");
        assert_eq!(prompt["expiresIn"], 300);
        assert!(prompt.get("device_code").is_none());
    }
}
