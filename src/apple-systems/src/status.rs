//! What a system is doing, as the other app supports say it.

use std::{fs, os::unix::net::UnixStream};

use serde::Serialize;

use crate::{
    firmware::Firmware,
    licence::Licence,
    places::Places,
    size::Size,
    system::System,
    unit::{State as UnitState, Unit},
};

/// Where a system is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    New,
    SettingUp,
    Failed,
    Off,
    Starting,
    Running,
}

/// The status, printed as a line of JSON.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    state: State,
    detail: String,
    /// How far the step under way is, from 0 to 100, when that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<f64>,
    /// The setup's step under way, in `steps`.
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    steps: Vec<String>,
}

/// Everything a status is told from.
#[derive(Clone, Debug)]
struct Seen {
    setup: UnitState,
    running: UnitState,
    is_set_up: bool,
    /// The person was asked about the licence, and has not answered.
    is_asked: bool,
    has_screen: bool,
    downloaded: u64,
    /// Bytes unpacked so far, once that is under way.
    unpacked: Option<u64>,
    problem: Option<String>,
}

impl Status {
    pub fn of(system: System) -> Self {
        let places = Places::of(system);
        let unpacked = || fs::read_to_string(places.progress()).ok()?.parse().ok();
        Seen {
            setup: Unit::Setup.state(system),
            running: Unit::System.state(system),
            is_set_up: places.is_set_up(),
            is_asked: !Licence::is_settled(&places),
            has_screen: UnixStream::connect(places.screen()).is_ok(),
            downloaded: places.downloaded(),
            unpacked: unpacked(),
            problem: places.problem(),
        }
        .status(system)
    }

    fn new(state: State, detail: impl Into<String>) -> Self {
        Self {
            state,
            detail: detail.into(),
            percent: None,
            step: None,
            steps: Vec::new(),
        }
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

impl Seen {
    fn status(self, system: System) -> Status {
        let name = system.name();
        match (self.setup, self.running) {
            (UnitState::Active, _) if !self.is_set_up => self.setting_up(system),
            _ if !self.is_set_up => match self.problem {
                Some(why) => Status::new(State::Failed, why),
                None if self.setup == UnitState::Failed => {
                    let why = "The setup was stopped. Trying again goes on from there.";
                    Status::new(State::Failed, why)
                }
                None => Status::new(State::New, ""),
            },
            (_, UnitState::Active) if self.has_screen => Status::new(State::Running, ""),
            (_, UnitState::Active) => Status::new(State::Starting, format!("{name} is starting")),
            (_, UnitState::Failed) => Status::new(
                State::Off,
                format!("{name} stopped by itself the last time"),
            ),
            (_, UnitState::Idle) => Status::new(State::Off, ""),
        }
    }

    fn setting_up(&self, system: System) -> Status {
        let name = system.name();
        if self.is_asked {
            return Status::new(
                State::SettingUp,
                "Waiting for your answer on the notification about Apple's licence",
            );
        }
        let whole = Firmware::of(system).bytes();
        let (step, detail, percent) = if let Some(bytes) = self.unpacked {
            let detail = format!("Unpacking {name}: {} so far", Size::of(bytes));
            (1, detail, None)
        } else if self.downloaded >= whole {
            (0, "Checking the download".to_owned(), None)
        } else {
            let have = Size::of(self.downloaded);
            let detail = format!(
                "Downloading {name} from Apple: {have} of {}",
                Size::of(whole)
            );
            (0, detail, Some(have.percent_of(Size::of(whole))))
        };
        Status {
            percent,
            step: Some(step),
            steps: vec![format!("Download {name}"), "Unpack it".to_owned()],
            ..Status::new(State::SettingUp, detail)
        }
    }
}

#[cfg(test)]
mod tests;
