//! What a person can have a system do, and what its units run.

use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use app_support_common::tool::Tool;
use app_windows_machine::{Desktop, Machine};
use losos_words::t;

use crate::{
    engine::Engine,
    places::Places,
    power::Power,
    setup::Setup,
    system::System,
    unit::{State, Unit},
};

/// An order to a system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Act {
    SetUp,
    Start,
    Stop,
    Screen,
    Install(PathBuf),
    /// An app, with a file of the machine's if there is one.
    Open(String, Option<String>),
    /// The machine's files, for sshfs.
    Files,
    /// The setup itself, in its unit.
    Prepare,
    /// The machine itself, in its unit.
    Run,
    /// How its unit shuts the machine down.
    PowerOff,
}

impl Act {
    pub fn named(words: &[&str]) -> Option<Self> {
        match *words {
            ["setup"] => Some(Self::SetUp),
            ["start"] => Some(Self::Start),
            ["stop"] => Some(Self::Stop),
            ["screen"] => Some(Self::Screen),
            ["install", file] => Some(Self::Install(PathBuf::from(file))),
            ["open", id] => Some(Self::Open(id.to_owned(), None)),
            ["open", id, file] => Some(Self::Open(id.to_owned(), Some(file.to_owned()))),
            // sshfs adds what it would tell ssh.
            ["files", ..] => Some(Self::Files),
            ["prepare"] => Some(Self::Prepare),
            ["run"] => Some(Self::Run),
            ["power-off"] => Some(Self::PowerOff),
            _ => None,
        }
    }

    pub fn obey(self, system: System) -> Result<(), String> {
        // It is in use for as long as an app of it is open. What its units
        // run is no use of it, nor is a folder that is open in Files.
        let _held = match self {
            Self::Prepare | Self::Run | Self::PowerOff => None,
            Self::Stop | Self::Files => {
                system.sleep().wake().map_err(|why| why.to_string())?;
                None
            }
            _ => system.sleep().hold().ok(),
        };
        match self {
            Self::SetUp => Unit::Setup.start(system),
            Self::Start => Self::start(system),
            Self::Stop => Self::stop(system),
            // Neither has a screen of its own: its terminal is where the
            // rest of it is reached.
            Self::Screen => Self::open(system, "foot", None),
            Self::Open(id, file) => Self::open(system, &id, file.as_deref()),
            Self::Files => {
                Self::start(system)?;
                Self::desktop(system).files().map_err(|why| why.to_string())
            }
            Self::Install(file) => {
                Self::start(system)?;
                let installed = Self::desktop(system).install(&file);
                installed.map_err(|why| why.to_string())
            }
            Self::Prepare => Setup::of(system).run(),
            Self::Run => Engine::of(system).run(),
            Self::PowerOff => Power::of(&Places::of(system)).off(),
        }
    }

    pub fn machine(system: System) -> Machine {
        let unit = Unit::System.name(system);
        Machine::new(system.name(), &unit, Places::of(system).runtime())
    }

    pub fn desktop(system: System) -> Desktop {
        Desktop::new(Self::machine(system), system.key(), system.command())
    }

    /// Starts the machine if it is off, and waits until its apps can be
    /// opened.
    fn start(system: System) -> Result<(), String> {
        if !Places::of(system).is_set_up() {
            return Err(t!("%{name} is not set up", name = system.name()));
        }
        Self::switch_on(system, Duration::from_mins(10))
    }

    /// The same for one that is still being set up.
    pub fn switch_on(system: System, patience: Duration) -> Result<(), String> {
        let (name, machine) = (system.name(), Self::machine(system));
        if machine.answers() {
            return Ok(());
        }
        Unit::System.start(system)?;
        let started = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(500));
            if machine.answers() {
                return Ok(());
            }
            if Unit::System.state(system) != State::Active {
                return Err(t!("%{name} stopped while starting", name));
            }
            if started.elapsed() > patience {
                let minutes = patience.as_secs() / 60;
                return Err(t!(
                    "%{name} was not ready after %{minutes} minutes",
                    name,
                    minutes
                ));
            }
        }
    }

    /// Stops the setup too: the person changed their mind, and what was
    /// downloaded stays for the next time.
    fn stop(system: System) -> Result<(), String> {
        Unit::Setup.stop(system)?;
        Unit::System.stop(system)
    }

    /// Opens an app, and stays as long as it does, so that the desktop knows
    /// that it is open. Nobody sees what this prints, so a failure is a
    /// notification.
    fn open(system: System, id: &str, file: Option<&str>) -> Result<(), String> {
        let opened = Self::start(system).and_then(|()| {
            let ended = Self::desktop(system).open(id, file);
            ended.map_err(|why| why.to_string())
        });
        if let Err(why) = &opened {
            Self::tell(t!("The app could not be opened"), why);
        }
        opened
    }

    pub fn tell(title: &str, text: &str) {
        // The desktop's app for the system tells the same.
        let _ = Tool::new(
            "notify-send",
            ["--app-name=LosOS", "--icon=computer", title, text],
        )
        .run();
    }
}
