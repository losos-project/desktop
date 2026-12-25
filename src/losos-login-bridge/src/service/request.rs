//! What the join service is asked, and what it answers.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::join::Joined;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    /// The box's name on the company network.
    pub host: String,
    /// The certificate fingerprint the administrator compared with the
    /// box's pages.
    pub fingerprint: String,
    /// An administrator of the box, and their password.
    pub user: String,
    pub password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admin_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Request {
    Join(JoinRequest),
    Leave {},
}

/// The answer to a join: the joined box, or why not, and whether a code
/// from the administrator's authenticator app would get further.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Joining {
    /// Joined; `directory` says whether the box gave this computer a token
    /// for its people list (an older box has no such route).
    Joined {
        joined: Box<Joined>,
        directory: bool,
    },
    Failed {
        error: String,
        need_code: bool,
    },
}

impl Joining {
    pub(super) fn failed(error: impl Into<String>) -> Self {
        Joining::Failed {
            error: error.into(),
            need_code: false,
        }
    }

    #[must_use]
    pub fn to_json(&self) -> Value {
        match self {
            Joining::Joined { joined, directory } => {
                json!({ "joined": joined, "directory": directory })
            }
            Joining::Failed { error, need_code } => {
                json!({ "error": error, "needCode": need_code })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_read_as_the_service_expects() {
        let line = r#"{"join":{"host":"mattbox.local","fingerprint":"AB:CD","user":"matus","password":"pw","code":"123456"}}"#;
        let Request::Join(request) = serde_json::from_str(line).unwrap() else {
            panic!("a join");
        };
        assert_eq!(request.code.as_deref(), Some("123456"));
        assert_eq!(request.admin_groups, [""; 0]);
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"leave":{}}"#).unwrap(),
            Request::Leave {}
        );
    }

    #[test]
    fn a_join_says_when_a_code_would_help() {
        let failed = Joining::Failed {
            error: "LosOS Login asks for a verification code.".into(),
            need_code: true,
        };
        assert_eq!(failed.to_json()["needCode"], true);
    }
}
