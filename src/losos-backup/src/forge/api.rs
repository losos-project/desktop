//! What the backups ask of LosOS Repos: whose token this is, and a private
//! repository by a name. LosOS Repos answers GraphQL at `/api/graphql`; a
//! box that has not updated to v0.9 has no such address and is asked at
//! `/api/v1`, in Forgejo's shapes.

use serde_json::{json, Value};

use crate::{encode_segment, Error};

/// One account's way to LosOS Repos.
pub(super) struct Api<'a> {
    agent: &'a ureq::Agent,
    base: &'a str,
    auth: String,
}

/// Why a question got no answer.
enum Unanswered {
    /// The box has no GraphQL.
    Old,
    /// LosOS Repos refused, with a status and its reason.
    Refused(u64, String),
    /// The request itself failed.
    Failed(Error),
}

impl From<Unanswered> for Error {
    fn from(why: Unanswered) -> Self {
        match why {
            Unanswered::Old => Self::new("LosOS Repos has no GraphQL API"),
            Unanswered::Refused(_, reason) => Self::new(reason),
            Unanswered::Failed(error) => error,
        }
    }
}

impl<'a> Api<'a> {
    /// LosOS Repos at `base`, asked with `token`.
    pub(super) fn new(agent: &'a ureq::Agent, base: &'a str, token: &str) -> Self {
        Self {
            agent,
            base,
            auth: format!("token {token}"),
        }
    }

    /// The account the token belongs to.
    pub(super) fn login(&self) -> Result<String, Error> {
        let account = match self.ask("query { me { login } }", &json!({})) {
            Ok(data) => data["me"].clone(),
            Err(Unanswered::Old) => self.old_account()?,
            Err(Unanswered::Refused(401 | 403, _)) => return Err(Self::bad_token()),
            Err(why) => return Err(why.into()),
        };
        account["login"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::new("LosOS Repos did not say whose token it is."))
    }

    /// Makes the private repository `user/name` unless it is there.
    pub(super) fn ensure(&self, user: &str, name: &str, description: &str) -> Result<(), Error> {
        let new = json!({ "name": name, "private": true, "description": description });
        let there = self.ask(
            "query($owner: String!, $repo: String!) { repo(owner: $owner, repo: $repo) { name } }",
            &json!({ "owner": user, "repo": name }),
        );
        match there {
            Ok(_) => Ok(()),
            Err(Unanswered::Old) => self.old_ensure(user, name, &new),
            Err(Unanswered::Refused(404, _)) => {
                self.ask(
                    "mutation($input: NewRepoInput!) { repoCreate(input: $input) { name } }",
                    &json!({ "input": new }),
                )?;
                Ok(())
            }
            Err(why) => Err(why.into()),
        }
    }

    /// The `data` LosOS Repos answers `query` with.
    fn ask(&self, query: &str, variables: &Value) -> Result<Value, Unanswered> {
        let reply = self
            .agent
            .post(&format!("{}/api/graphql", self.base))
            .set("Authorization", &self.auth)
            .send_json(json!({ "query": query, "variables": variables }));
        let answer = match reply {
            Ok(answer) => answer,
            Err(ureq::Error::Status(404 | 405, _)) => return Err(Unanswered::Old),
            Err(ureq::Error::Status(status @ (401 | 403), _)) => {
                return Err(Unanswered::Refused(
                    status.into(),
                    "LosOS Repos refused the token.".to_owned(),
                ))
            }
            Err(error) => return Err(Unanswered::Failed(error.into())),
        };
        let mut answer: Value = answer
            .into_json()
            .map_err(|error| Unanswered::Failed(error.into()))?;
        Self::refusal(&answer).map_or_else(|| Ok(answer["data"].take()), Err)
    }

    /// The first error in `answer`, with the status its route gave it.
    fn refusal(answer: &Value) -> Option<Unanswered> {
        let error = answer["errors"].get(0)?;
        Some(Unanswered::Refused(
            error["extensions"]["status"].as_u64().unwrap_or_default(),
            error["message"].as_str().unwrap_or_default().to_owned(),
        ))
    }

    fn bad_token() -> Error {
        Error::new("LosOS Repos did not accept that token.")
    }

    /// [`Self::login`]'s account on a box older than v0.9.
    fn old_account(&self) -> Result<Value, Error> {
        let reply = self
            .agent
            .get(&format!("{}/api/v1/user", self.base))
            .set("Authorization", &self.auth)
            .call();
        match reply {
            Err(ureq::Error::Status(401 | 403, _)) => Err(Self::bad_token()),
            reply => Ok(reply?.into_json()?),
        }
    }

    /// [`Self::ensure`] on a box older than v0.9.
    fn old_ensure(&self, user: &str, name: &str, new: &Value) -> Result<(), Error> {
        let repo = format!(
            "{}/api/v1/repos/{}/{}",
            self.base,
            encode_segment(user),
            encode_segment(name)
        );
        match self
            .agent
            .get(&repo)
            .set("Authorization", &self.auth)
            .call()
        {
            Ok(_) => return Ok(()),
            Err(ureq::Error::Status(404, _)) => {}
            Err(e) => return Err(e.into()),
        }
        self.agent
            .post(&format!("{}/api/v1/user/repos", self.base))
            .set("Authorization", &self.auth)
            .send_json(new)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
