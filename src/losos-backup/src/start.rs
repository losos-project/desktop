//! Starting the `LosOS` boxes machine, when no other one has the box.

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use tracing::info;

use crate::{
    boxes::{self, Missing, Route, MACHINE_WAIT},
    Error,
};

/// Who wants the machine started. For most people that takes an
/// administrator's password, which polkit's dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// The person, at the screen, who can expect a dialog.
    Asked,
    /// The hourly timer, which must never raise one.
    Timer,
}

impl Start {
    /// Who started a run: the timer passes `--if-due`.
    #[must_use]
    pub fn by(if_due: bool) -> Self {
        if if_due {
            Self::Timer
        } else {
            Self::Asked
        }
    }

    /// The way to `name` now, starting a `LosOS` boxes machine when one is
    /// needed; it is left running, as the person is choosing a box and
    /// signing in at the screen.
    ///
    /// # Errors
    /// Nothing on this network answers to `name`.
    pub fn route(self, name: &str) -> Result<Route, Error> {
        let hosts = boxes::hosts_dir();
        match boxes::find(name, &hosts) {
            Ok(route) => Ok(route),
            Err(Missing::NotRouted) => self.machine_for(name, &hosts).map(|(route, _)| route),
            Err(Missing::NotFound(why)) => {
                Err(Error::new(format!("{name} is not on this network ({why})")))
            }
        }
    }

    /// Starts the first stopped `LosOS` boxes machine and waits until it lists
    /// `name`. Returns the route and the machine started, which the run stops
    /// again.
    ///
    /// # Errors
    /// There is no machine to start, it may not be started, or it does not
    /// see `name`.
    pub fn machine_for(self, name: &str, hosts_dir: &Path) -> Result<(Route, String), Error> {
        let all = boxes::machines();
        let Some(machine) = all.iter().find(|machine| !machine.running) else {
            return Err(Error::new(if all.is_empty() {
                "This computer reaches LosOS boxes through a LosOS boxes machine, and has none. Make one in Machines from the losos-boxes template."
                    .to_owned()
            } else {
                format!("The LosOS boxes machine is running and does not see {name}.")
            }));
        };
        let machine = &machine.name;
        self.may_start(machine, Self::granted)?;
        info!(%machine, "starting the LosOS boxes machine to reach the box");
        boxes::machine_command("start", machine)?;
        let deadline = Instant::now() + MACHINE_WAIT;
        while Instant::now() < deadline {
            if let Ok(route) = boxes::find(name, hosts_dir) {
                return Ok((route, machine.clone()));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        let _ = boxes::machine_command("stop", machine);
        Err(Error::new(format!(
            "The LosOS boxes machine {machine} did not see {name} within {} minutes.",
            MACHINE_WAIT.as_secs() / 60
        )))
    }

    /// Refuses the timer a start that would ask for a password.
    fn may_start(self, machine: &str, granted: impl FnOnce() -> bool) -> Result<(), Error> {
        if self == Self::Asked || granted() {
            return Ok(());
        }
        Err(Error::new(format!(
            "The LosOS boxes machine {machine} is not running. An administrator can start it in Machines."
        )))
    }

    /// Whether polkit lets this person manage machines without a password.
    fn granted() -> bool {
        Command::new("pkcheck")
            .args(["--action-id", "org.losos.machines.manage", "--process"])
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timer_starts_no_machine_that_needs_a_password() {
        let why = Start::by(true).may_start("boxes", || false).unwrap_err();
        assert!(why.message.contains("boxes is not running"), "{why}");
        assert!(why.message.contains("administrator"), "{why}");
        assert!(Start::by(true).may_start("boxes", || true).is_ok());
    }

    #[test]
    fn someone_at_the_screen_may_be_asked() {
        assert!(Start::by(false).may_start("boxes", || false).is_ok());
    }
}
