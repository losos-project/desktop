//! Asking LosOS Login about a name and password.
//!
//! LosOS Login is Authelia (modules/identity.nix in the LosOS repository),
//! and this talks to it the way its own sign-in page does, under `/auth/`:
//!
//! 1. `POST /auth/api/firstfactor` with the name and password, which sets
//!    the session cookie;
//! 2. `GET /auth/api/authz/auth-request` for the box's own address, the
//!    question nginx asks before every admin page: 200 says who the
//!    session is, with their groups in `Remote-Groups`; 401 that their
//!    account wants a second factor first; 403 that a rule keeps them out;
//! 3. for a second factor, the code from their authenticator app,
//!    `POST /auth/api/secondfactor/totp`, and the question again;
//! 4. `POST /auth/api/logout` once done ([`Session`]'s drop).
//!
//! A passkey cannot be asked for through PAM, so an account that only has
//! one is told so instead.

mod answers;
mod session;

use crate::join::{Joined, Way};

pub use answers::{cookie_header, person_from_headers, second_factor, SecondFactor};
pub use session::{Session, CODE_PROMPT};

/// Someone LosOS Login accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub display_name: String,
    pub email: Option<String>,
    pub groups: Vec<String>,
}

/// What LosOS Login said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted(Person),
    /// It said no, with a sentence for the login screen.
    Refused(String),
    /// It could not be asked: no way answered, or LosOS Login itself was
    /// down behind the box's nginx.
    Unreachable(String),
}

/// Asks LosOS Login about `user` and `password`, each way in turn until
/// one answers. `ask_code` asks the person for their authenticator app's
/// code, when their account wants one; `None` means they gave none.
pub fn sign_in(
    joined: &Joined,
    user: &str,
    password: &str,
    ask_code: &mut dyn FnMut(&str) -> Option<String>,
) -> Outcome {
    let mut why = String::from("this computer is joined to no box it can reach");
    for way in joined.ways() {
        match sign_in_by(&way, user, password, ask_code) {
            Outcome::Unreachable(e) => {
                tracing::info!(base = way.base(), error = %e, "LosOS Login did not answer");
                why = e;
            }
            outcome => return outcome,
        }
    }
    Outcome::Unreachable(why)
}

/// One way's answer.
pub fn sign_in_by(
    way: &Way,
    user: &str,
    password: &str,
    ask_code: &mut dyn FnMut(&str) -> Option<String>,
) -> Outcome {
    match Session::open(way, user, password, ask_code) {
        Ok((_session, person)) => Outcome::Accepted(person),
        Err(outcome) => outcome,
    }
}
