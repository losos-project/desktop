//! Looking at the PC: the container, the setup's unit and their files.

use std::fs;

use crate::{
    choice::Choice, guest::Guest, message::Message, monitor::Monitor, places::Places, room::Room,
    server::Server, sign::Sign, tool::Tool,
};

/// The guest's container.
#[derive(Clone, Debug, PartialEq)]
pub enum Container {
    Missing,
    /// Also one that was made but never started.
    Stopped,
    /// Running, before the guest's screen is up, saying what it does.
    Says(Message),
    /// Running, with the guest's own screen up.
    Up,
    /// Running, but its guest is paused until the disk has room again.
    Full,
    /// Running, but macOS has not found the disk it starts from yet.
    Seeking,
    /// Running, but macOS has not found that disk for too long.
    Stuck,
    /// Running, and the guest's app server answers.
    Ready,
}

/// The setup's unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    Idle,
    Active,
    Failed,
}

/// Everything a guest's status is told from.
#[derive(Clone, Debug)]
pub struct Observed {
    /// This person can use KVM.
    pub kvm: bool,
    pub container: Container,
    pub unit: Unit,
    /// The guest has been through its setup before.
    pub set_up: bool,
    /// The person's word on macOS off a Mac.
    pub choice: Choice,
    /// Bytes of the container's image so far, while it downloads.
    pub pulled: Option<u64>,
    /// Bytes the guest's disk takes up.
    pub disk: u64,
    /// Why the setup gave up.
    pub problem: Option<String>,
}

impl Observed {
    pub fn of(guest: Guest) -> Self {
        let places = Places::of(guest);
        let container = Container::of(guest);
        let unit = Unit::named(guest.unit());
        let problem = places.problem().or_else(|| {
            (container == Container::Stopped)
                .then(|| Container::last_error(guest))
                .flatten()
        });
        Self {
            kvm: Self::has_kvm(),
            choice: Choice::on(guest),
            container,
            unit,
            set_up: places.has_apps(),
            pulled: places.pulled(),
            disk: places.disk(),
            problem,
        }
    }

    /// Whether this person can use KVM.
    pub fn has_kvm() -> bool {
        let mut kvm = fs::File::options();
        kvm.read(true).write(true).open("/dev/kvm").is_ok()
    }
}

impl Container {
    /// The page dockur's viewer shows until the guest's screen is up, or
    /// nothing once `finish.sh` has removed it. The web server's pid comes
    /// with the page, so without either the container is only starting.
    const LOOK: &str = "cd /run/shm && if [ -e msg.html ]; then cat msg.html; \
                        elif [ -e websocketd.pid ]; then echo; else exit 1; fi";

    fn of(guest: Guest) -> Self {
        let name = guest.name();
        let state = Tool::new(
            "podman",
            ["inspect", "--format", "{{.State.Status}}", "--", name],
        );
        match state.read().as_deref().map(str::trim) {
            None => Self::Missing,
            Some("running") => {
                match Tool::new("podman", ["exec", name, "sh", "-c", Self::LOOK]).read() {
                    Some(page) if page.trim().is_empty() => Self::up(guest),
                    Some(page) => Self::Says(Message::parse(&page)),
                    // Podman itself runs nothing in a container once it
                    // cannot write its state.
                    None if Room::of(guest).is_some_and(Room::is_gone) => Self::Full,
                    None => Self::Says(Message::parse("Starting the virtual machine")),
                }
            }
            Some("exited" | "stopped" | "created") => Self::Stopped,
            Some(_) => Self::Says(Message::parse("Starting the virtual machine")),
        }
    }

    fn up(guest: Guest) -> Self {
        if Server(guest).answers() {
            Self::Ready
        } else if Monitor(guest).is_out_of_room() {
            Self::Full
        } else {
            match Sign::on(guest) {
                Sign::Hidden => Self::Up,
                Sign::Shown => Self::Seeking,
                Sign::Stays => Self::Stuck,
            }
        }
    }

    /// The last error a stopped container logged since it was last started:
    /// `❯ ERROR: No space left`.
    fn last_error(guest: Guest) -> Option<String> {
        let started = "{{.State.StartedAt.Format \"2006-01-02T15:04:05Z07:00\"}}";
        let inspect = ["inspect", "--format", started, "--", guest.name()];
        let started = Tool::new("podman", inspect).read()?;
        let logs = ["logs", "--since", started.trim(), guest.name()];
        let log = Tool::new("podman", logs).read_all();
        let error = log
            .lines()
            .rev()
            .find_map(|line| line.split_once("ERROR: "))?
            .1;
        let error = error.split('\u{1b}').next().unwrap_or(error).trim();
        (!error.is_empty()).then(|| error.to_owned())
    }
}

impl Unit {
    pub fn named(unit: &str) -> Self {
        let show = ["--user", "show", "--value", "--property=ActiveState", unit];
        match Tool::new("systemctl", show)
            .read()
            .as_deref()
            .map(str::trim)
        {
            Some("active" | "activating" | "reloading") => Self::Active,
            Some("failed") => Self::Failed,
            _ => Self::Idle,
        }
    }
}
