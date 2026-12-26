//! One sign-in to LosOS Login, from the password to the log-out.

use serde_json::{json, Value};

use super::{
    answers::{accepted, cookie_header, denied, person_from_headers, second_factor, unreachable},
    Outcome, Person, SecondFactor,
};
use crate::join::Way;

/// What the person is asked for their authenticator app's code.
pub const CODE_PROMPT: &str = "Verification code from LosOS Login: ";

/// A signed-in session with LosOS Login, logged out when dropped, so the
/// box keeps none for a login that has already happened.
pub struct Session {
    agent: ureq::Agent,
    base: String,
    cookie: String,
}

/// What the question about the session answered.
enum Answer {
    Person(Person),
    SecondFactor,
    Denied,
}

impl Session {
    /// Signs `user` in through `way`.
    ///
    /// # Errors
    /// The [`Outcome`] that says why not.
    pub fn open(
        way: &Way,
        user: &str,
        password: &str,
        ask_code: &mut dyn FnMut(&str) -> Option<String>,
    ) -> Result<(Session, Person), Outcome> {
        let agent = way.agent().map_err(|e| Outcome::Unreachable(e.message))?;
        let base = way.base();
        let first = agent
            .post(&format!("{base}/auth/api/firstfactor"))
            .send_json(json!({
                "username": user,
                "password": password,
                "keepMeLoggedIn": false,
            }));
        let cookie = match first {
            Ok(response) => cookie_header(response.all("set-cookie")),
            Err(ureq::Error::Status(401 | 403, _)) => {
                return Err(Outcome::Refused(
                    "LosOS Login did not accept that name and password.".into(),
                ))
            }
            Err(e) => return Err(unreachable(e)),
        };
        let session = Session {
            agent,
            base,
            cookie,
        };
        let person = match session.ask()? {
            Answer::Person(p) => p,
            Answer::Denied => return Err(denied(user)),
            Answer::SecondFactor => session.second_factor(user, ask_code)?,
        };
        let person = accepted(person, user)?;
        Ok((session, person))
    }

    /// `GET` one of the box's own pages as the signed-in person.
    ///
    /// # Errors
    /// When the box cannot be reached, refuses or answers no JSON.
    pub fn get_json(&self, path: &str) -> Result<Value, crate::Error> {
        Ok(self
            .agent
            .get(&format!("{}{path}", self.base))
            .set("Cookie", &self.cookie)
            .call()?
            .into_json()?)
    }

    /// `POST` JSON to one of the box's own pages as the signed-in person:
    /// its answer, or `None` when the box has no such page (404).
    ///
    /// # Errors
    /// When the box cannot be reached, refuses or answers no JSON.
    pub fn post_json(&self, path: &str, body: &Value) -> Result<Option<Value>, crate::Error> {
        match self
            .agent
            .post(&format!("{}{path}", self.base))
            .set("Cookie", &self.cookie)
            .send_json(body)
        {
            Ok(response) => Ok(Some(response.into_json()?)),
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn ask(&self) -> Result<Answer, Outcome> {
        let answer = self
            .agent
            .get(&format!("{}/auth/api/authz/auth-request", self.base))
            .set("Cookie", &self.cookie)
            .set("X-Original-Method", "GET")
            .set("X-Original-URL", &format!("{}/", self.base))
            .call();
        match answer {
            Ok(response) => Ok(person_from_headers(|name| response.header(name))
                .map_or(Answer::Denied, Answer::Person)),
            Err(ureq::Error::Status(401, _)) => Ok(Answer::SecondFactor),
            Err(ureq::Error::Status(403, _)) => Ok(Answer::Denied),
            Err(e) => Err(unreachable(e)),
        }
    }

    fn second_factor(
        &self,
        user: &str,
        ask_code: &mut dyn FnMut(&str) -> Option<String>,
    ) -> Result<Person, Outcome> {
        let info: Value = self
            .agent
            .get(&format!("{}/auth/api/user/info", self.base))
            .set("Cookie", &self.cookie)
            .call()
            .map_err(unreachable)?
            .into_json()
            .map_err(|e| Outcome::Unreachable(e.to_string()))?;
        if second_factor(&info) == SecondFactor::PasskeyOnly {
            return Err(Outcome::Refused(format!(
                "Your LosOS Login account asks for a passkey, which this login screen cannot take. \
                 Add an authenticator app to it at {}/auth/ to log in here.",
                self.base
            )));
        }
        let Some(code) = ask_code(CODE_PROMPT) else {
            return Err(Outcome::Refused(
                "LosOS Login asks for a verification code.".into(),
            ));
        };
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        match self
            .agent
            .post(&format!("{}/auth/api/secondfactor/totp", self.base))
            .set("Cookie", &self.cookie)
            .send_json(json!({ "token": code }))
        {
            Ok(_) => {}
            Err(ureq::Error::Status(401 | 403, _)) => {
                return Err(Outcome::Refused(
                    "LosOS Login did not accept that code.".into(),
                ))
            }
            Err(e) => return Err(unreachable(e)),
        }
        match self.ask()? {
            Answer::Person(p) => Ok(p),
            Answer::Denied | Answer::SecondFactor => Err(denied(user)),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self
            .agent
            .post(&format!("{}/auth/api/logout", self.base))
            .set("Cookie", &self.cookie)
            .send_json(json!({}));
    }
}
