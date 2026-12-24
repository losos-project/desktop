//! What a guest is doing, told from what was [`Observed`].

use serde::Serialize;

use crate::{
    choice::Choice,
    guest::Guest,
    message::Message,
    observe::{Container, Observed, Unit},
    puredarwin::PureDarwin,
    size::Size,
    stage::Stage,
};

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
        let status = match choice {
            Choice::PureDarwin => PureDarwin::observe().status(),
            _ => Observed::of(guest).status(guest),
        };
        status.choosing(choice)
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

impl Observed {
    /// The status these observations add up to.
    pub fn status(&self, guest: Guest) -> Status {
        let name = guest.name();
        match (&self.container, self.unit) {
            (Container::Ready, _) => Status::new(State::Running, ""),
            // PureDarwin, the other answer, needs no KVM.
            (Container::Missing, Unit::Active) if self.choice == Choice::Open => Status::new(
                State::SettingUp,
                "Waiting for your answer on the notification about Apple's licence",
            ),
            (Container::Missing, _) if self.choice == Choice::Open => Status::new(State::New, ""),
            _ if !self.kvm => Status::new(
                State::Unsupported,
                format!(
                    "{name} runs in a virtual machine, and this computer has none to offer: \
                     virtualisation (KVM) is off or missing."
                ),
            ),
            (Container::Full, _) => Status::new(
                State::Failed,
                format!(
                    "The disk is full and {name} waits where it was; free up some space, \
                     then try again."
                ),
            ),
            (Container::Missing, Unit::Active) => self.pulling(guest),
            (Container::Missing, Unit::Idle) => Status::new(State::New, ""),
            (Container::Says(message), _) if self.set_up => {
                Status::new(State::Starting, message.text.clone())
            }
            (Container::Up, _) if self.set_up => {
                Status::new(State::Starting, format!("{name} is starting"))
            }
            (Container::Says(message), _) => Self::preparing(guest, message),
            (Container::Up, _) => self.installing(guest),
            (Container::Stopped, _) if self.set_up => Status::new(State::Off, ""),
            // Podman is about to start it, or start it again.
            (Container::Stopped, Unit::Active) => {
                Self::preparing(guest, &Message::parse("Starting the virtual machine"))
            }
            (Container::Stopped, _) => self.failed(format!("{name} stopped before it was set up.")),
            (Container::Missing, Unit::Failed) => {
                self.failed("The setup was stopped. Set up starts it again.".to_owned())
            }
        }
    }

    /// Failed, for the reason the setup left, or else `otherwise`.
    fn failed(&self, otherwise: String) -> Status {
        Status::new(State::Failed, self.problem.clone().unwrap_or(otherwise))
    }

    fn pulling(&self, guest: Guest) -> Status {
        let Some(pulled) = self.pulled else {
            return Status::at(guest, Stage::Machine, "Starting", None);
        };
        let total = guest.image_bytes();
        let detail = format!(
            "Downloading the virtual machine: {} of {}",
            Size(pulled.min(total)),
            Size(total)
        );
        Status::at(
            guest,
            Stage::Machine,
            detail,
            Some(Size(pulled).percent_of(Size(total))),
        )
    }

    fn preparing(guest: Guest, message: &Message) -> Status {
        let stage = if message.downloads() {
            Stage::Download
        } else {
            Stage::Prepare
        };
        Status::at(guest, stage, message.text.clone(), message.percent)
    }

    /// The guest's own installer reports no progress out here, but what it
    /// has written shows that it moves.
    fn installing(&self, guest: Guest) -> Status {
        let detail = match guest {
            Guest::Windows => "Windows is installing itself",
            Guest::Macos => "macOS needs you on its own screen, to install it and set it up",
        };
        let detail = if self.disk < 100_000_000 {
            detail.to_owned()
        } else {
            format!("{detail}. {} on its disk so far", Size(self.disk))
        };
        Status::at(guest, Stage::Install, detail, None)
    }
}

#[cfg(test)]
mod tests;
