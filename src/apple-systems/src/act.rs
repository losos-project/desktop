//! What a person can have a system do, and what its units run.

use std::{
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use app_support_common::question::Card;
use losos_words::t;

use crate::{
    installer::Installer,
    kernel::Kernel,
    licence::Licence,
    mac_apps::MacApps,
    places::Places,
    screen::Screen,
    setup::Setup,
    system::System,
    unit::{State, Unit},
};

/// An order to a system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Act {
    SetUp,
    /// The person's answer to what is asked first, which starts the setup
    /// or leaves everything as it is.
    Answer(String),
    Start,
    Stop,
    Screen,
    Install(PathBuf),
    OpenUrl(String),
    /// The setup itself, in its unit.
    Prepare,
    /// The system itself, in its unit.
    Run,
    /// What `Run` starts in the system's network.
    Kernel,
    /// What `Kernel` starts in the sandbox of a system that draws with the
    /// graphics card.
    Draw,
}

impl Act {
    pub fn named(words: &[&str]) -> Option<Self> {
        match *words {
            ["setup"] => Some(Self::SetUp),
            ["answer", id] => Some(Self::Answer(id.to_owned())),
            ["start"] => Some(Self::Start),
            ["stop"] => Some(Self::Stop),
            ["screen"] => Some(Self::Screen),
            ["install", file] => Some(Self::Install(PathBuf::from(file))),
            ["open-url", url] => Some(Self::OpenUrl(url.to_owned())),
            ["prepare"] => Some(Self::Prepare),
            ["run"] => Some(Self::Run),
            ["kernel"] => Some(Self::Kernel),
            ["draw"] => Some(Self::Draw),
            _ => None,
        }
    }

    pub fn obey(self, system: System) -> Result<(), String> {
        let places = Places::of(system);
        // It is in use for as long as its screen is shown. What its units run
        // is no use of it.
        let _held = match self {
            Self::Prepare | Self::Run | Self::Kernel | Self::Draw => None,
            Self::Stop => {
                system.sleep().wake().map_err(|why| why.to_string())?;
                None
            }
            _ => system.sleep().hold().ok(),
        };
        match self {
            Self::SetUp => Unit::Setup.start(system),
            Self::Answer(id) => {
                if Licence::answer(system, &places, &id)? {
                    Unit::Setup.start(system)
                } else {
                    Ok(())
                }
            }
            Self::Start => Self::start(system, &places),
            Self::Stop => Self::stop(system, &places),
            Self::Screen => Self::screen(system, &places),
            Self::Install(image) if system.is_mac() => MacApps::of(&places).install(&image),
            Self::Install(file) => Installer::of(&places).install(system, &file),
            Self::OpenUrl(url) => Installer::of(&places).open(system, &url),
            Self::Prepare => Setup::of(system).run(),
            Self::Run => Kernel::of(system).run(),
            Self::Kernel => Kernel::of(system).boot(),
            Self::Draw => Kernel::of(system).draw(),
        }
    }

    /// Starts the system and waits until it serves its screen.
    fn start(system: System, places: &Places) -> Result<(), String> {
        let name = system.name();
        if !places.is_set_up() {
            return Err(t!("%{name} is not set up", name));
        }
        Unit::System.start(system)?;
        let patience = Duration::from_mins(5);
        let started = Instant::now();
        while UnixStream::connect(places.screen()).is_err() {
            thread::sleep(Duration::from_millis(500));
            if Unit::System.state(system) != State::Active {
                return Err(t!("%{name} stopped while starting", name));
            }
            if started.elapsed() > patience {
                return Err(t!("%{name} has no screen after five minutes", name));
            }
        }
        Ok(())
    }

    /// Stops the setup too: the person changed their mind, and what was
    /// downloaded stays for the next time.
    fn stop(system: System, places: &Places) -> Result<(), String> {
        // Or the question would stay on screen, with nothing behind it.
        Card::at(places.card()).close();
        Unit::Setup.stop(system)?;
        Unit::System.stop(system)
    }

    fn screen(system: System, places: &Places) -> Result<(), String> {
        let name = system.name();
        let served =
            UnixStream::connect(places.screen()).map_err(|_| t!("%{name} is not running", name))?;
        Screen::show(system, served)
    }
}

#[cfg(test)]
mod tests;
