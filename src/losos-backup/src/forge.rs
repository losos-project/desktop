//! LosOS Repos, the box's Git server at `/git/`: a private repository per
//! repository in the home, and the push. Its API has Forgejo's shapes for
//! what this uses, so a box still on Forgejo answered the same.
//!
//! Each repository's branches and tags are pushed as they are, forced, and
//! a branch deleted at home is deleted on the box, so the box's copy is a
//! mirror. What is not committed yet goes too, as one commit on the branch
//! `losos-backup/uncommitted`: the work tree, untracked files included but
//! not ignored ones, on top of `HEAD`. It is made in a scratch repository
//! ([`crate::scratch`]), so the repository's index, branches and stash stay
//! as they were, and nothing its configuration names is run.
//!
//! The configs (`~/.config` and the home's dotfiles, [`crate::walk::is_config`])
//! go to a repository of their own, `<computer>-config`, as a history: a
//! commit each run that finds them changed, on `main`, which the run
//! continues from the box's copy so that the history survives this
//! computer losing its own.
//!
//! git does the pushing, with everything it needs in its environment
//! rather than its command line, which other accounts can read: the token,
//! the box's certificate as the only CA, and the box's name pinned to the
//! address the run goes through.
//! Git LFS objects go up through LFS's batch API after the push.

use std::path::Path;

use serde_json::{json, Value};

use crate::{boxes::Route, encode_segment, Error};

mod configs;
mod git;
mod lfs;
mod names;
mod push;

pub(crate) use git::{git, git_bytes, ident};
pub use names::{repo_name, Names};

/// The branch uncommitted work is pushed to.
pub const UNCOMMITTED: &str = "losos-backup/uncommitted";

/// LosOS Repos' address on `box_name`.
#[must_use]
pub fn base(box_name: &str) -> String {
    format!("https://{box_name}/git")
}

// There was a sign-in with a name and password here, which asked Forgejo
// for a token. LosOS Repos, which replaced Forgejo on the box, takes no
// passwords: the token comes from LosOS Login's sign-in (`crate::login`),
// or is made in LosOS Repos' own settings and checked by `check_token`.

/// The account `token` belongs to, which also says LosOS Repos took it.
///
/// # Errors
/// When the box cannot be reached, refuses the token or names no account.
pub fn check_token(agent: &ureq::Agent, base: &str, token: &str) -> Result<String, Error> {
    let user: Value = agent
        .get(&format!("{base}/api/v1/user"))
        .set("Authorization", &format!("token {token}"))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(401 | 403, _) => {
                Error::new("LosOS Repos did not accept that token.")
            }
            e => Error::from(e),
        })?
        .into_json()?;
    user.get("login")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::new("LosOS Repos did not say whose token it is."))
}

/// A person's account in LosOS Repos.
pub struct Forge<'a> {
    agent: &'a ureq::Agent,
    route: &'a Route,
    base: String,
    user: String,
    token: String,
    /// The box's certificate, for git.
    cert_file: &'a Path,
}

impl<'a> Forge<'a> {
    /// `user`'s account, with `token`, reached through `route`.
    #[must_use]
    pub fn new(
        agent: &'a ureq::Agent,
        route: &'a Route,
        user: &str,
        token: &str,
        cert_file: &'a Path,
    ) -> Self {
        Self {
            agent,
            base: base(&route.name),
            route,
            user: user.to_owned(),
            token: token.to_owned(),
            cert_file,
        }
    }

    /// Makes the private repository `name` unless it is there.
    ///
    /// # Errors
    /// When the box cannot be reached or refuses to make it.
    pub fn ensure(&self, name: &str, description: &str) -> Result<(), Error> {
        let auth = format!("token {}", self.token);
        let repo = format!(
            "{}/api/v1/repos/{}/{}",
            self.base,
            encode_segment(&self.user),
            encode_segment(name)
        );
        match self.agent.get(&repo).set("Authorization", &auth).call() {
            Ok(_) => return Ok(()),
            Err(ureq::Error::Status(404, _)) => {}
            Err(e) => return Err(e.into()),
        }
        self.agent
            .post(&format!("{}/api/v1/user/repos", self.base))
            .set("Authorization", &auth)
            .send_json(json!({
                "name": name,
                "private": true,
                "description": description,
            }))?;
        Ok(())
    }

    /// The repository's clone URL.
    #[must_use]
    pub fn url(&self, name: &str) -> String {
        format!(
            "{}/{}/{}.git",
            self.base,
            encode_segment(&self.user),
            encode_segment(name)
        )
    }
}
