//! What a person can have a system do, and what its units run.

use std::{
    os::unix::net::UnixStream,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use crate::{
    installer::Installer,
    kernel::Kernel,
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
}

impl Act {
    pub fn named(words: &[&str]) -> Option<Self> {
        match *words {
            ["setup"] => Some(Self::SetUp),
            ["start"] => Some(Self::Start),
            ["stop"] => Some(Self::Stop),
            ["screen"] => Some(Self::Screen),
            ["install", file] => Some(Self::Install(PathBuf::from(file))),
            ["open-url", url] => Some(Self::OpenUrl(url.to_owned())),
            ["prepare"] => Some(Self::Prepare),
            ["run"] => Some(Self::Run),
            ["kernel"] => Some(Self::Kernel),
            _ => None,
        }
    }

    pub fn obey(self, system: System) -> Result<(), String> {
        let places = Places::of(system);
        match self {
            Self::SetUp => Unit::Setup.start(system),
            Self::Start => Self::start(system, &places),
            Self::Stop => Self::stop(system),
            Self::Screen => Self::screen(system, &places),
            Self::Install(file) => Installer::of(&places).install(system, &file),
            Self::OpenUrl(url) => Installer::of(&places).open(system, &url),
            Self::Prepare => Setup(system).run(),
            Self::Run => Kernel(system).run(),
            Self::Kernel => Kernel(system).boot(),
        }
    }

    /// Starts the system and waits until it serves its screen.
    fn start(system: System, places: &Places) -> Result<(), String> {
        const PATIENCE: Duration = Duration::from_mins(5);
        let name = system.name();
        if !places.is_set_up() {
            return Err(format!("{name} is not set up"));
        }
        Unit::System.start(system)?;
        let started = Instant::now();
        while UnixStream::connect(places.screen()).is_err() {
            thread::sleep(Duration::from_millis(500));
            if Unit::System.state(system) != State::Active {
                return Err(format!("{name} stopped while starting"));
            }
            if started.elapsed() > PATIENCE {
                return Err(format!("{name} has no screen after five minutes"));
            }
        }
        Ok(())
    }

    /// Stops the setup too: the person changed their mind, and what was
    /// downloaded stays for the next time.
    fn stop(system: System) -> Result<(), String> {
        Unit::Setup.stop(system)?;
        Unit::System.stop(system)
    }

    fn screen(system: System, places: &Places) -> Result<(), String> {
        let name = system.name();
        let served =
            UnixStream::connect(places.screen()).map_err(|_| format!("{name} is not running"))?;
        Screen::show(system, served)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_file_and_an_address() {
        let act = Act::named(&["install", "app.ipa"]);
        assert_eq!(act, Some(Act::Install(PathBuf::from("app.ipa"))));
        assert_eq!(Act::named(&["install"]), None);
        assert_eq!(Act::named(&["dance"]), None);
    }
}
