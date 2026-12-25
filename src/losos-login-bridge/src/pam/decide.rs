//! The module's judgement about one login, apart from PAM and homed
//! themselves, which tests stand in for.

use crate::{
    homed::{Known, Record},
    join::Joined,
    login::{Outcome, Person},
    valid_user_name, Error,
};

/// What the person at the login screen is asked and told.
pub trait Conversation {
    /// The user name, asked for if the application gave none.
    fn user(&mut self) -> Option<String>;
    /// The password, asked for if no module before has.
    fn password(&mut self) -> Option<String>;
    /// One more answer: shown as typed, or hidden.
    fn ask(&mut self, prompt: &str, shown: bool) -> Option<String>;
    /// A line to show: an error, or news.
    fn tell(&mut self, message: &str, error: bool);
}

/// What homed does for the module; [`super::System`] is the real one.
pub trait Homes {
    /// What userdb knows about the name.
    fn lookup(&self, user: &str) -> Known;
    /// Makes the company account.
    ///
    /// # Errors
    /// When homed refuses.
    fn create(&self, person: &Person, joined: &Joined, password: &str) -> Result<(), Error>;
    /// Brings its record up to date with LosOS Login.
    ///
    /// # Errors
    /// When homed refuses.
    fn update(&self, record: &Record, person: &Person, joined: &Joined) -> Result<(), Error>;
    /// Whether the password opens the home.
    fn authenticate(&self, user: &str, password: &str) -> bool;
    /// Re-keys the home from the old password to the new one.
    ///
    /// # Errors
    /// When homed refuses.
    fn passwd(&self, user: &str, old: &str, new: &str) -> Result<(), Error>;
}

/// What the module answers PAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Not the bridge's to decide.
    StepAside,
    /// The company account is ready for `pam_systemd_home`.
    Ready,
    /// LosOS Login refused.
    Refused,
    /// Nothing can check this person now.
    Unavailable,
    /// Something here failed.
    Failed,
}

/// The asker [`decide`] takes: [`crate::login::sign_in`] in the module, a stand-in
/// in tests.
pub type Ask<'a> =
    dyn FnMut(&Joined, &str, &str, &mut dyn FnMut(&str) -> Option<String>) -> Outcome + 'a;

/// The module's whole judgement, with its I/O passed in.
pub fn decide(
    joined: Option<&Joined>,
    conv: &mut dyn Conversation,
    homes: &dyn Homes,
    ask: &mut Ask<'_>,
) -> Decision {
    let Some(joined) = joined else {
        return Decision::StepAside;
    };
    let Some(user) = conv.user().filter(|u| valid_user_name(u)) else {
        return Decision::StepAside;
    };
    let record = match homes.lookup(&user) {
        Known::Other => return Decision::StepAside,
        Known::Home(r) if !r.is_company(joined) => return Decision::StepAside,
        Known::Home(r) => Some(r),
        Known::Nobody => None,
    };
    let Some(password) = conv.password() else {
        return Decision::Refused;
    };
    let outcome = {
        let mut code = |prompt: &str| conv.ask(prompt, true);
        ask(joined, &user, &password, &mut code)
    };
    match (outcome, record) {
        // Locked between logins because the box no longer lists them
        // (`crate::sync`). homed checks the lock only in PAM's account
        // step, which not every program runs, so it is refused here too.
        (Outcome::Unreachable(_), Some(record)) if record.locked => {
            conv.tell(
                &format!(
                    "{user} is locked on this computer. LosOS Login at {} has to let them in again.",
                    joined.host
                ),
                true,
            );
            Decision::Refused
        }
        (Outcome::Unreachable(why), Some(_)) => {
            tracing::info!(%user, %why, "LosOS Login is out of reach; homed decides");
            Decision::StepAside
        }
        (Outcome::Unreachable(why), None) => {
            conv.tell(
                &format!(
                    "This computer cannot reach LosOS Login at {} to set it up for {user}: {why}",
                    joined.host
                ),
                true,
            );
            Decision::Unavailable
        }
        (Outcome::Refused(why), _) => {
            conv.tell(&why, true);
            Decision::Refused
        }
        (Outcome::Accepted(person), None) => {
            conv.tell(
                &format!("Setting up this computer for {}…", person.display_name),
                false,
            );
            match homes.create(&person, joined, &password) {
                Ok(()) => Decision::Ready,
                Err(e) => {
                    conv.tell(&format!("Could not set up {user}'s account: {e}"), true);
                    Decision::Failed
                }
            }
        }
        (Outcome::Accepted(person), Some(record)) => {
            if let Err(e) = homes.update(&record, &person, joined) {
                // Their old name or groups for one more login is no reason
                // to keep them out.
                tracing::warn!(%user, error = %e, "could not bring the record up to date");
            }
            if homes.authenticate(&user, &password) {
                return Decision::Ready;
            }
            let Some(old) = conv.ask(
                "Your LosOS Login password has changed. Your previous password, to move this computer to the new one: ",
                false,
            ) else {
                return Decision::Refused;
            };
            match homes.passwd(&user, &old, &password) {
                Ok(()) => Decision::Ready,
                Err(e) => {
                    conv.tell(
                        &format!("This computer kept the previous password: {e}"),
                        true,
                    );
                    Decision::Refused
                }
            }
        }
    }
}
