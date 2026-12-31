//! What a guest is doing, told from what was [`Observed`].

use serde::Serialize;

use crate::{
    choice::Choice, guest::Guest, observe::Observed, puredarwin::PureDarwin, stage::Stage,
};

mod told;

/// Where a guest is, as `android-app-support status` says it for Android.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Unsupported,
    New,
    SettingUp,
    Failed,
    Off,
    Starting,
    Running,
}

/// What runs in the guest's place, when it is not the guest itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Runs {
    PureDarwin,
}

/// The status, printed as a line of JSON.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<Runs>,
    /// The person chose the system, and can choose the other one now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub choice: bool,
    pub detail: String,
    /// How far the step under way is, from 0 to 100, when that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    /// The setup's step under way, in `steps`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
}

impl Status {
    /// What the PC shows of `guest`, or of what runs in its place.
    pub fn of(guest: Guest) -> Self {
        let choice = Choice::on(guest);
        let look = choice.sleep(guest).look();
        let status = match choice {
            _ if look.is_none() => Self::asleep(choice),
            Choice::PureDarwin => PureDarwin::observe().status(),
            _ => Observed::of(guest).status(guest),
        };
        status.choosing(choice)
    }

    /// A system that sleeps is off to the person, and Start wakes it.
    fn asleep(choice: Choice) -> Self {
        Self {
            system: (choice == Choice::PureDarwin).then_some(Runs::PureDarwin),
            ..Self::new(State::Off, "")
        }
    }

    pub fn new(state: State, detail: impl Into<String>) -> Self {
        Self {
            state,
            system: None,
            choice: false,
            detail: detail.into(),
            percent: None,
            step: None,
            steps: Vec::new(),
        }
    }

    fn at(guest: Guest, stage: Stage, detail: impl Into<String>, percent: Option<f64>) -> Self {
        Self {
            percent,
            step: Some(stage.index()),
            steps: Stage::labels(guest),
            ..Self::new(State::SettingUp, detail)
        }
    }

    /// With the choice of system open to the person again, if they made one
    /// and nothing runs or is being set up.
    pub fn choosing(mut self, choice: Choice) -> Self {
        let idle = matches!(
            self.state,
            State::Unsupported | State::New | State::Failed | State::Off
        );
        self.choice = idle && choice.is_answer();
        self
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
