//! What a person can have a guest do.

use std::{
    thread,
    time::{Duration, Instant},
};

use crate::{choice::Choice, guest::Guest, puredarwin::PureDarwin, server::Server, tool::Tool};

/// An order to a guest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    SetUp,
    Start,
    Stop,
    Screen,
    Ready,
}

impl Act {
    pub fn named(verb: &str) -> Option<Self> {
        match verb {
            "setup" => Some(Self::SetUp),
            "start" => Some(Self::Start),
            "stop" => Some(Self::Stop),
            "screen" => Some(Self::Screen),
            "ready" => Some(Self::Ready),
            _ => None,
        }
    }

    /// Has `guest` do it, or what runs in its place.
    pub fn obey(self, guest: Guest) -> Result<(), String> {
        match Choice::on(guest) {
            Choice::PureDarwin => PureDarwin::act(self),
            _ => self.run(guest),
        }
    }

    fn run(self, guest: Guest) -> Result<(), String> {
        match self {
            Self::SetUp => Self::set_up(guest),
            Self::Start => Self::start(guest),
            Self::Stop => Self::stop(guest),
            Self::Screen => Self::screen(guest),
            Self::Ready if Server(guest).answers() => Ok(()),
            Self::Ready => Err(format!("{} is not ready", guest.name())),
        }
    }

    /// Starts the person's setup unit, which carries on by itself, and a
    /// container that an earlier setup left stopped.
    fn set_up(guest: Guest) -> Result<(), String> {
        if Self::is_stopped(guest) {
            Self::container(guest, "start")?;
        }
        let unit = guest.unit();
        // Only a unit that failed has something to reset.
        let _ = Tool::new("systemctl", ["--user", "reset-failed", unit]).run();
        Tool::new("systemctl", ["--user", "--no-block", "start", unit]).run()
    }

    /// Starts the container and waits for the guest to answer. The setup
    /// unit runs too: it hands the guest what a newer image brought.
    fn start(guest: Guest) -> Result<(), String> {
        const PATIENCE: Duration = Duration::from_mins(5);
        Self::set_up(guest)?;
        let started = Instant::now();
        while !Server(guest).answers() {
            if Self::is_stopped(guest) {
                return Err(format!("{} stopped while starting", guest.name()));
            }
            if started.elapsed() > PATIENCE {
                return Err(format!("{} has not answered in five minutes", guest.name()));
            }
            thread::sleep(Duration::from_secs(1));
        }
        Ok(())
    }

    /// A shutdown as from the guest's own power button; the compose file
    /// gives it two minutes.
    fn stop(guest: Guest) -> Result<(), String> {
        Self::container(guest, "stop")
    }

    /// The guest's own screen, from dockur's web viewer, whose port here
    /// Podman chose.
    fn screen(guest: Guest) -> Result<(), String> {
        let viewer = Tool::new("podman", ["port", "--", guest.name(), "8006/tcp"])
            .read()
            .and_then(|ports| Some(ports.lines().next()?.trim().to_owned()))
            .filter(|address| !address.is_empty())
            .ok_or_else(|| format!("{} is not running", guest.name()))?;
        Tool::new("xdg-open", [format!("http://{viewer}/")]).run()
    }

    fn container(guest: Guest, verb: &str) -> Result<(), String> {
        Tool::new("podman", ["container", verb, "--", guest.name()]).run()
    }

    fn is_stopped(guest: Guest) -> bool {
        Tool::new(
            "podman",
            [
                "inspect",
                "--format",
                "{{.State.Status}}",
                "--",
                guest.name(),
            ],
        )
        .read()
        .is_some_and(|state| matches!(state.trim(), "exited" | "stopped" | "created"))
    }
}
