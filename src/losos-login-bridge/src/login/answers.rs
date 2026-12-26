//! What LosOS Login's answers mean: the cookies, the person, the second factor
//! they have, and why someone is not let in.

use serde_json::Value;

use super::{Outcome, Person};

pub(super) fn accepted(person: Person, user: &str) -> Result<Person, Outcome> {
    // The session is the one this call made, so anything else would be
    // LosOS Login renaming people, which it does not do.
    if person.name == user {
        Ok(person)
    } else {
        Err(Outcome::Refused(format!(
            "LosOS Login signed in {} instead of {user}.",
            person.name
        )))
    }
}

pub(super) fn denied(user: &str) -> Outcome {
    Outcome::Refused(format!("LosOS Login does not let {user} in."))
}

pub(super) fn unreachable(e: ureq::Error) -> Outcome {
    match e {
        ureq::Error::Status(code, response) => {
            Outcome::Unreachable(format!("{} answered {code}", response.get_url()))
        }
        ureq::Error::Transport(t) => Outcome::Unreachable(t.to_string()),
    }
}

/// The `Cookie` header that sends back every cookie in `set_cookie`, the
/// `Set-Cookie` lines of a response.
pub fn cookie_header(set_cookie: Vec<&str>) -> String {
    set_cookie
        .into_iter()
        .filter_map(|line| line.split(';').next())
        .map(str::trim)
        .filter(|pair| pair.contains('='))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The person an authz answer names: `Remote-User`, `Remote-Name`,
/// `Remote-Email` and the comma-separated `Remote-Groups`.
pub fn person_from_headers<'a>(header: impl Fn(&str) -> Option<&'a str>) -> Option<Person> {
    let get = |name: &str| header(name).map(str::trim).filter(|v| !v.is_empty());
    let name = get("remote-user")?.to_owned();
    Some(Person {
        display_name: get("remote-name").unwrap_or(&name).to_owned(),
        email: get("remote-email").map(str::to_owned),
        groups: get("remote-groups")
            .map(|g| {
                g.split(',')
                    .map(str::trim)
                    .filter(|g| !g.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        name,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum SecondFactor {
    /// A code from an authenticator app, which PAM can ask for.
    Code,
    /// A passkey or nothing PAM can ask for.
    PasskeyOnly,
}

/// Which second factor `/auth/api/user/info` says the person has.
pub fn second_factor(info: &Value) -> SecondFactor {
    let data = info.get("data").unwrap_or(info);
    if data.get("has_totp").and_then(Value::as_bool) == Some(true) {
        SecondFactor::Code
    } else {
        SecondFactor::PasskeyOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sends_every_cookie_back() {
        assert_eq!(
            cookie_header(vec![
                "losos_session=abc; expires=Wed, 28 Oct 2026 18:00:00 GMT; path=/; HttpOnly; Secure",
                "other=1",
                "; broken",
            ]),
            "losos_session=abc; other=1"
        );
        assert_eq!(cookie_header(Vec::new()), "");
    }

    #[test]
    fn reads_the_person_from_the_answer() {
        let headers = [
            ("remote-user", "ada"),
            ("remote-name", "Ada Lovelace"),
            ("remote-email", ""),
            ("remote-groups", "losos-admins, staff,"),
        ];
        let person =
            person_from_headers(|name| headers.iter().find(|(k, _)| *k == name).map(|(_, v)| *v))
                .unwrap();
        assert_eq!(
            person,
            Person {
                name: "ada".into(),
                display_name: "Ada Lovelace".into(),
                email: None,
                groups: vec!["losos-admins".into(), "staff".into()],
            }
        );
        assert_eq!(person_from_headers(|_| None), None);
        let bare = person_from_headers(|n| (n == "remote-user").then_some("bob")).unwrap();
        assert_eq!(bare.display_name, "bob");
        assert_eq!(bare.groups, [""; 0]);
    }

    #[test]
    fn asks_for_a_code_only_when_there_is_an_app() {
        let info = json!({"status": "OK", "data": {"display_name": "Ada", "method": "totp",
            "has_totp": true, "has_webauthn": true, "has_duo": false}});
        assert_eq!(second_factor(&info), SecondFactor::Code);
        let passkey = json!({"status": "OK", "data": {"has_totp": false, "has_webauthn": true}});
        assert_eq!(second_factor(&passkey), SecondFactor::PasskeyOnly);
    }

    #[test]
    fn a_login_names_the_person_who_typed() {
        let ada = Person {
            name: "ada".into(),
            display_name: "Ada".into(),
            email: None,
            groups: Vec::new(),
        };
        assert_eq!(accepted(ada.clone(), "ada"), Ok(ada.clone()));
        assert!(matches!(accepted(ada, "bob"), Err(Outcome::Refused(_))));
    }
}
