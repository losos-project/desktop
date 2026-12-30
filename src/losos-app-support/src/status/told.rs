//! The status that what was [`Observed`] adds up to.

use super::{State, Status};
use crate::{
    choice::Choice,
    guest::Guest,
    message::Message,
    observe::{Container, Observed, Unit},
    size::Size,
    stage::Stage,
};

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
            (Container::Stuck, _) => Status::new(
                State::Failed,
                format!(
                    "{name} has looked for the disk it starts from for half an hour \
                     and not found it. Try again restarts it."
                ),
            ),
            (Container::Missing, Unit::Active) => self.pulling(guest),
            (Container::Missing, Unit::Idle) => Status::new(State::New, ""),
            (Container::Says(message), _) if self.set_up => {
                Status::new(State::Starting, message.text.clone())
            }
            (Container::Seeking, _) if self.set_up => {
                Status::new(State::Starting, Self::seeking(name))
            }
            (Container::Seeking, _) => Status::at(guest, Stage::Install, Self::seeking(name), None),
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

    fn seeking(name: &str) -> String {
        format!("{name} is still looking for the disk it starts from. This can take minutes.")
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
