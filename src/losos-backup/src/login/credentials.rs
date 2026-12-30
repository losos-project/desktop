//! This computer's credentials, which lososd makes for a LosOS Login token.

use serde_json::{json, Value};

use crate::Error;

/// One app's credential for this computer, as lososd made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credential {
    /// The account's own name in the app, which its paths use.
    pub user: String,
    /// The app password or token.
    pub secret: String,
}

/// What `POST /api/devices/backups` answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    pub cloud: Option<Credential>,
    pub git: Option<Credential>,
    /// The box runs no LosOS Repos: repositories go to LosOS Cloud as files.
    pub git_off: bool,
    /// Why an app made nothing, when the other did.
    pub problems: Vec<String>,
}

/// Trades `token` for this computer's credentials, named for `host`.
///
/// # Errors
/// When the box cannot be reached, is too old or refuses.
pub fn credentials(
    agent: &ureq::Agent,
    box_name: &str,
    token: &str,
    host: &str,
) -> Result<Credentials, Error> {
    let reply: Value = agent
        .post(&format!("https://{box_name}/api/devices/backups"))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/json")
        .send_json(json!({ "device": host }))
        .map_err(|e| match e {
            ureq::Error::Status(404 | 405, _) => Error::new(
                "This box cannot make credentials for backups yet. Update the box, or sign in to LosOS cloud with a password.",
            ),
            ureq::Error::Status(_, response) => {
                let body = response.into_string().unwrap_or_default();
                Error::new(
                    serde_json::from_str::<Value>(&body)
                        .ok()
                        .and_then(|v| v.get("error")?.as_str().map(str::to_owned))
                        .unwrap_or_else(|| crate::server_message(&body)),
                )
            }
            ureq::Error::Transport(_) => e.into(),
        })?
        .into_json()?;
    Ok(parse(&reply))
}

/// Reads lososd's answer.
pub fn parse(reply: &Value) -> Credentials {
    let one = |app: &str, secret: &str| {
        let doc = reply.get(app)?;
        Some(Credential {
            user: doc.get("user")?.as_str()?.to_owned(),
            secret: doc.get(secret)?.as_str()?.to_owned(),
        })
    };
    // LosOS Repos was LosOS Git before v0.9.
    Credentials {
        cloud: one("cloud", "appPassword"),
        git: one("repos", "token").or_else(|| one("git", "token")),
        git_off: ["reposOff", "gitOff"]
            .iter()
            .any(|key| reply.get(key).and_then(Value::as_bool) == Some(true)),
        problems: reply
            .get("problems")
            .and_then(Value::as_array)
            .map(|p| {
                p.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_credentials_or_one() {
        let both = parse(&json!({
            "cloud": {"user": "notshared", "appPassword": "a-b-c", "path": "/remote.php/dav/files/notshared/"},
            "repos": {"user": "notshared", "token": "t0k", "path": "/repos/"},
        }));
        assert_eq!(both.cloud.unwrap().user, "notshared");
        assert_eq!(both.git.unwrap().secret, "t0k");
        let one = parse(&json!({
            "cloud": {"user": "ada", "appPassword": "x"},
            "repos": null,
            "reposOff": true,
        }));
        assert!(one.git.is_none() && one.git_off);
        let refused = parse(&json!({
            "cloud": null,
            "repos": {"user": "ada", "token": "t"},
            "problems": ["LosOS Cloud could not be reached."],
        }));
        assert!(refused.cloud.is_none());
        assert_eq!(refused.problems.len(), 1);
    }
}
