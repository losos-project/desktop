//! What a person can have a guest do.

use std::{
    thread,
    time::{Duration, Instant},
};

use losos_words::t;

use crate::{
    choice::Choice, guest::Guest, monitor::Monitor, places::Places, puredarwin::PureDarwin,
    room::Room, screen::Screen, server::Server, sign::Sign, tool::Tool,
};

/// An order to a guest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    SetUp,
    Start,
    Stop,
    Screen,
    Ready,
    Wait,
    Resume,
    Room,
}

impl Act {
    /// How long a container may be down before it is over, and not just
    /// about to be started again by Podman after a failure.
    const DOWN: Duration = Duration::from_secs(30);

    pub fn named(verb: &str) -> Option<Self> {
        match verb {
            "setup" => Some(Self::SetUp),
            "start" => Some(Self::Start),
            "stop" => Some(Self::Stop),
            "screen" => Some(Self::Screen),
            "ready" => Some(Self::Ready),
            "wait" => Some(Self::Wait),
            "resume" => Some(Self::Resume),
            "room" => Some(Self::Room),
            _ => None,
        }
    }

    /// Has `guest` do it, or what runs in its place.
    pub fn obey(self, guest: Guest) -> Result<(), String> {
        let choice = Choice::on(guest);
        let sleep = choice.sleep(guest);
        // Its screen is in use while this shows it.
        let _held = match self {
            Self::Screen => sleep.hold().ok(),
            Self::Ready if sleep.is_asleep() => return Err(format!("{} sleeps", guest.name())),
            Self::Ready | Self::Room => None,
            _ => {
                sleep.wake().map_err(|why| why.to_string())?;
                None
            }
        };
        match choice {
            Choice::PureDarwin => PureDarwin::act(self),
            // Only the person opens the question, never their signing in.
            Choice::Open if self == Self::Resume => Ok(()),
            _ => self.run(guest),
        }
    }

    fn run(self, guest: Guest) -> Result<(), String> {
        match self {
            Self::SetUp | Self::Resume => Self::set_up(guest),
            Self::Start => Self::start(guest),
            Self::Stop => Self::stop(guest),
            Self::Screen => Self::screen(guest),
            Self::Ready if Server(guest).answers() => Ok(()),
            Self::Ready => Err(t!("%{name} is not ready", name = guest.name())),
            Self::Wait => {
                let answers = || Server(guest).answers();
                Self::wait(guest, answers, Duration::from_secs(10), Duration::MAX)
            }
            Self::Room => Room::check(guest),
        }
    }

    /// Starts the person's setup unit, which carries on by itself, and a
    /// container that an earlier setup left stopped, or its guest that a
    /// full disk paused or that could not start. The first setup is noted,
    /// for `resume` to go on with if a restart cuts it off.
    fn set_up(guest: Guest) -> Result<(), String> {
        let places = Places::of(guest);
        let container = Self::inspect(guest, "{{.State.Status}}");
        if matches!(container.as_deref(), Some("exited" | "stopped" | "created")) {
            places.sign_gone();
            Self::switch_on(guest)?;
        } else if Monitor(guest).is_out_of_room() {
            Monitor(guest).resume();
        } else if Sign::on(guest) == Sign::Stays {
            Monitor(guest).reset();
            places.sign_gone();
        }
        // The apps of one that is gone may still be listed.
        if container.is_none() || !places.has_apps() {
            places.begin().map_err(|error| error.to_string())?;
        }
        let unit = guest.unit();
        // Only a unit that failed has something to reset.
        let _ = Tool::new("systemctl", ["--user", "reset-failed", unit]).run();
        Tool::new("systemctl", ["--user", "--no-block", "start", unit]).run()
    }

    /// Starts the container and waits for the guest to answer. The setup
    /// unit runs too: it hands the guest what a newer image brought.
    fn start(guest: Guest) -> Result<(), String> {
        Self::set_up(guest)?;
        let answers = || Server(guest).answers();
        Self::wait(
            guest,
            answers,
            Duration::from_secs(1),
            Duration::from_mins(5),
        )
    }

    /// Waits until the guest is `there`, looking every `pause`. One that fails
    /// at once may never be seen running, only started once more.
    fn wait(
        guest: Guest,
        there: impl Fn() -> bool,
        pause: Duration,
        patience: Duration,
    ) -> Result<(), String> {
        let began = Instant::now();
        let (mut up, mut last) = (began, None);
        while !there() {
            let now = Self::inspect(guest, "{{.State.Status}} {{.RestartCount}}");
            let running = now.as_ref().is_some_and(|now| now.starts_with("running"));
            if running || now != last {
                (up, last) = (Instant::now(), now);
            } else if up.elapsed() >= Self::DOWN {
                return Err(t!("%{name} stopped while starting", name = guest.name()));
            }
            if began.elapsed() > patience {
                return Err(t!(
                    "%{name} has not answered in five minutes",
                    name = guest.name()
                ));
            }
            thread::sleep(pause);
        }
        Ok(())
    }

    /// A shutdown as from the guest's own power button; the compose file
    /// gives it two minutes. A setup is over with it, not cut off.
    fn stop(guest: Guest) -> Result<(), String> {
        Places::of(guest).end();
        // Or it would wait for the container and call this a failure.
        let _ = Tool::new("systemctl", ["--user", "stop", guest.unit()]).run();
        if Self::inspect(guest, "{{.State.Status}}").is_none() {
            return Ok(());
        }
        Tool::new("podman", ["container", "stop", "--", guest.name()]).run()
    }

    /// Shows the guest's own screen, once there is one: a guest that is
    /// still being downloaded has none.
    fn screen(guest: Guest) -> Result<(), String> {
        let state = Self::inspect(guest, "{{.State.Status}}");
        if state.as_deref() != Some("running") {
            return Err(t!("%{name} is not running", name = guest.name()));
        }
        let screen = Screen(guest);
        let is_up = || screen.is_up();
        Self::wait(guest, is_up, Duration::from_secs(2), Duration::MAX)?;
        screen.show()
    }

    /// Starts the container in a scope of its own: Podman leaves what
    /// watches it, and forwards its ports, with the unit that runs this,
    /// and all of a unit's processes end with it.
    fn switch_on(guest: Guest) -> Result<(), String> {
        let name = guest.name();
        let scope = ["--user", "--scope", "--collect", "--quiet"];
        let start = ["podman", "container", "start", "--", name];
        Tool::new("systemd-run", scope.into_iter().chain(start))
            .run()
            .map_err(|why| format!("{why}\n{}", t!("The virtual machine could not be started.")))
    }

    /// What Podman says of the container, if there is one.
    fn inspect(guest: Guest, format: &str) -> Option<String> {
        let said = Tool::new(
            "podman",
            ["inspect", "--format", format, "--", guest.name()],
        );
        Some(said.read()?.trim().to_owned())
    }
}
