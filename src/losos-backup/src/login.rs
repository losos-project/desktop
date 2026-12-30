//! Signing the backups in through LosOS Login, the box's own sign-in.
//!
//! The device code flow, as `losos agents install` signs its companion in:
//! the box gives a link and a short code, the person opens the link in a
//! browser, signs in with their password and their second factor when they
//! have one, and approves "LosOS Desktop backups" on LosOS Login's consent
//! page. Nothing typed here, so an account with a passkey or a code from an
//! app backs up like any other.
//!
//! The token LosOS Login then hands out is good for ten minutes and for one
//! request: `POST /api/devices/backups`, where lososd makes this computer a
//! LosOS Cloud app password and a LosOS Repos token of the person's own. Those
//! are what the runs use, as after a sign-in with a password; the LosOS
//! Login token is dropped.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Error;

mod code;
mod credentials;

pub use code::DeviceCode;
pub use credentials::{credentials, parse, Credential, Credentials};

/// LosOS Login's name for the backups (`losos_access::BACKUPS_CLIENT_ID`).
pub const CLIENT_ID: &str = "losos-backups";

const SCOPE: &str = "openid profile";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// LosOS Login's address on `box_name`.
#[must_use]
pub fn base(box_name: &str) -> String {
    format!("https://{box_name}/auth")
}

fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", crate::encode_segment(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// The OAuth `error` of a refused request, or its status.
fn oauth_error(e: ureq::Error) -> Result<String, Error> {
    match e {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            Ok(serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v.get("error")?.as_str().map(str::to_owned))
                .unwrap_or_else(|| format!("status {code}")))
        }
        ureq::Error::Transport(_) => Err(e.into()),
    }
}

/// Asks LosOS Login for a code.
///
/// # Errors
/// When the box cannot be reached, or is too old to know the backups.
pub fn start(agent: &ureq::Agent, box_name: &str) -> Result<DeviceCode, Error> {
    agent
        .post(&format!("{}/api/oidc/device-authorization", base(box_name)))
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .send_string(&form(&[("client_id", CLIENT_ID), ("scope", SCOPE)]))
        .map_err(|e| match e {
            ureq::Error::Status(400 | 401 | 404, _) => Error::new(
                "This box's LosOS Login does not know LosOS Desktop's backups yet. Update the box, or sign in to LosOS cloud with a password.",
            ),
            e => e.into(),
        })?
        .into_json()
        .map_err(Error::from)
}

/// Waits for the person to approve `code`, asking every `interval` seconds
/// as LosOS Login said, and returns the access token it then hands out.
///
/// # Errors
/// When the person turns it down, the code runs out or the box refuses.
pub fn finish(agent: &ureq::Agent, box_name: &str, code: &DeviceCode) -> Result<String, Error> {
    let mut interval = code.interval.max(1);
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    loop {
        std::thread::sleep(Duration::from_secs(interval));
        let answer = agent
            .post(&format!("{}/api/oidc/token", base(box_name)))
            .set("Content-Type", "application/x-www-form-urlencoded")
            .set("Accept", "application/json")
            .send_string(&form(&[
                ("grant_type", DEVICE_GRANT),
                ("device_code", &code.device_code),
                ("client_id", CLIENT_ID),
            ]));
        match answer {
            Ok(reply) => {
                let reply: Value = reply.into_json()?;
                return reply
                    .get("access_token")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| Error::new("LosOS Login gave no token."));
            }
            Err(e) => match oauth_error(e)?.as_str() {
                "authorization_pending" => {}
                "slow_down" => interval += 5,
                "access_denied" => {
                    return Err(Error::new("The sign-in was turned down in LosOS Login."));
                }
                "expired_token" => {
                    return Err(Error::new("The code ran out. Sign in again."));
                }
                other => {
                    return Err(Error::new(format!(
                        "LosOS Login refused the sign-in ({other})."
                    )));
                }
            },
        }
        if Instant::now() > deadline {
            return Err(Error::new("The code ran out. Sign in again."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_form() {
        assert_eq!(
            form(&[("grant_type", DEVICE_GRANT), ("scope", SCOPE)]),
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&scope=openid%20profile"
        );
    }
}
