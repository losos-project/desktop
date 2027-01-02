//! What a system is doing, as the other app supports say it.

use std::{fs, os::unix::net::UnixStream};

use app_support_common::{
    question::Question,
    status::{State, Status},
};
use losos_words::t;

use crate::{
    firmware::Firmware,
    licence::Licence,
    places::Places,
    size::Size,
    system::System,
    unit::{State as UnitState, Unit},
};

/// Everything a status is told from.
#[derive(Clone, Debug)]
pub struct Seen {
    setup: UnitState,
    running: UnitState,
    is_set_up: bool,
    /// What the person has to say about the licence first.
    question: Option<Question>,
    has_screen: bool,
    downloaded: u64,
    /// Bytes unpacked so far, once that is under way.
    unpacked: Option<u64>,
    problem: Option<String>,
}

impl Seen {
    /// What there is to see of a system now.
    pub fn of(system: System) -> Self {
        let places = Places::of(system);
        let look = system.sleep().look();
        let unpacked = || fs::read_to_string(places.progress()).ok()?.parse().ok();
        Self {
            setup: Unit::Setup.state(system),
            // One that sleeps is off to the person, and Start wakes it.
            running: match look {
                Some(_) => Unit::System.state(system),
                None => UnitState::Idle,
            },
            is_set_up: places.is_set_up(),
            question: Licence::question(system, &places),
            has_screen: UnixStream::connect(places.screen()).is_ok(),
            downloaded: places.downloaded(),
            unpacked: unpacked(),
            problem: places.problem(),
        }
    }

    pub fn status(mut self, system: System) -> Status {
        let question = self.question.take_if(|_| !self.is_set_up);
        self.told(system, question.is_some()).asking(question)
    }

    fn told(self, system: System, is_asked: bool) -> Status {
        let name = system.name();
        match (self.setup, self.running) {
            (UnitState::Active, _) if is_asked => Status::new(
                State::SettingUp,
                t!("Waiting for your answer about Apple's licence"),
            ),
            (UnitState::Active, _) if !self.is_set_up => self.setting_up(system),
            _ if !self.is_set_up => match self.problem {
                Some(why) => Status::new(State::Failed, why),
                None if self.setup == UnitState::Failed => {
                    let why = t!("The setup was stopped. Trying again goes on from there.");
                    Status::new(State::Failed, why)
                }
                None => Status::new(State::New, ""),
            },
            (_, UnitState::Active) if self.has_screen => Status::new(State::Running, ""),
            (_, UnitState::Active) => Status::new(State::Starting, t!("%{name} is starting", name)),
            (_, UnitState::Failed) => Status::new(
                State::Off,
                t!("%{name} stopped by itself the last time", name),
            ),
            (_, UnitState::Idle) => Status::new(State::Off, ""),
        }
    }

    fn setting_up(&self, system: System) -> Status {
        let name = system.name();
        let whole = Firmware::of(system).bytes();
        let (step, detail, percent) = if let Some(bytes) = self.unpacked {
            let detail = t!(
                "Unpacking %{name}: %{size} so far",
                name,
                size = Size::of(bytes)
            );
            (1, detail, None)
        } else if self.downloaded >= whole {
            (0, t!("Checking the download").to_owned(), None)
        } else {
            let have = Size::of(self.downloaded);
            let detail = t!(
                "Downloading %{name} from Apple: %{have} of %{whole}",
                name,
                have,
                whole = Size::of(whole)
            );
            (0, detail, Some(have.percent_of(Size::of(whole))))
        };
        let steps = vec![t!("Download %{name}", name), t!("Unpack it").to_owned()];
        Status::new(State::SettingUp, detail).at(step, steps, percent)
    }
}

#[cfg(test)]
mod tests;
