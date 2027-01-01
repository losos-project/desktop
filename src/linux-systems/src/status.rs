//! What a system is doing, as the other app supports say it.

use app_support_common::{
    size::Size,
    status::{State, Status},
};
use losos_words::t;

use crate::{
    act::Act,
    image::Image,
    places::Places,
    system::System,
    unit::{State as UnitState, Unit},
};

/// Everything a status is told from.
#[derive(Clone, Debug)]
pub struct Seen {
    setup: UnitState,
    running: UnitState,
    is_set_up: bool,
    /// Its disk is made, and the machine is getting itself ready.
    has_disk: bool,
    /// Its app server is up, so its apps can be opened.
    answers: bool,
    downloaded: u64,
    problem: Option<String>,
}

impl Seen {
    /// What there is to see of a system now.
    pub fn of(system: System) -> Self {
        let places = Places::of(system);
        let look = system.sleep().look();
        Self {
            setup: Unit::Setup.state(system),
            // One that sleeps is off to the person, and Start wakes it.
            running: match look {
                Some(_) => Unit::System.state(system),
                None => UnitState::Idle,
            },
            is_set_up: places.is_set_up(),
            has_disk: places.disk().exists(),
            answers: look.is_some() && Act::machine(system).answers(),
            downloaded: places.downloaded(),
            problem: places.problem(),
        }
    }

    pub fn status(self, system: System) -> Status {
        let name = system.name();
        match (self.setup, self.running) {
            (UnitState::Active, _) if !self.is_set_up => self.setting_up(system),
            _ if !self.is_set_up => match self.problem {
                Some(why) => Status::new(State::Failed, why),
                None if self.setup == UnitState::Failed => {
                    let why = t!("The setup was stopped. Trying again goes on from there.");
                    Status::new(State::Failed, why)
                }
                None => Status::new(State::New, ""),
            },
            (_, UnitState::Active) if self.answers => Status::new(State::Running, ""),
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
        let whole = Image::of(system).bytes();
        let (step, detail, percent) = if self.has_disk {
            let detail = t!(
                "%{name} is starting and installing what its apps need",
                name
            );
            (1, detail, None)
        } else if self.downloaded >= whole {
            (0, t!("Checking the download").to_owned(), None)
        } else {
            let (have, whole) = (Size::of(self.downloaded), Size::of(whole));
            let detail = t!(
                "Downloading %{name}: %{have} of %{whole}",
                name,
                have,
                whole
            );
            (0, detail, Some(have.percent_of(whole)))
        };
        let steps = vec![t!("Download %{name}", name), t!("Get it ready").to_owned()];
        Status::new(State::SettingUp, detail).at(step, steps, percent)
    }
}

#[cfg(test)]
mod tests;
