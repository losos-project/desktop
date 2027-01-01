//! The status that what was [`Observed`] adds up to.

use losos_words::t;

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
                t!("Waiting for your answer on the notification about Apple's licence"),
            ),
            (Container::Missing, _) if self.choice == Choice::Open => Status::new(State::New, ""),
            _ if !self.kvm => Status::new(
                State::Unsupported,
                t!(
                    "%{name} runs in a virtual machine, and this computer has none to offer: \
                     virtualisation (KVM) is off or missing.",
                    name
                ),
            ),
            (Container::Full, _) => Status::new(
                State::Failed,
                t!(
                    "The disk is full and %{name} waits where it was; free up some space, \
                     then try again.",
                    name
                ),
            ),
            (Container::Stuck, _) => Status::new(
                State::Failed,
                t!(
                    "%{name} has looked for the disk it starts from for half an hour \
                     and not found it. Try again restarts it.",
                    name
                ),
            ),
            (Container::Missing, Unit::Active) => self.pulling(guest),
            (Container::Missing, Unit::Idle) => Status::new(State::New, ""),
            (Container::Says(message), _) if self.set_up => {
                Status::new(State::Starting, message.said())
            }
            (Container::Seeking, _) if self.set_up => {
                Status::new(State::Starting, Self::seeking(name))
            }
            (Container::Seeking, _) => Status::at(guest, Stage::Install, Self::seeking(name), None),
            (Container::Up, _) if self.set_up => {
                Status::new(State::Starting, t!("%{name} is starting", name))
            }
            (Container::Says(message), _) => Self::preparing(guest, message),
            (Container::Up, _) => self.installing(guest),
            (Container::Stopped, _) if self.set_up => Status::new(State::Off, ""),
            // Podman is about to start it, or start it again.
            (Container::Stopped, Unit::Active) => {
                Self::preparing(guest, &Message::parse("Starting the virtual machine"))
            }
            (Container::Stopped, _) => {
                self.failed(t!("%{name} stopped before it was set up.", name))
            }
            (Container::Missing, Unit::Failed) => {
                self.failed(t!("The setup was stopped. Set up starts it again.").to_owned())
            }
        }
    }

    fn seeking(name: &str) -> String {
        t!(
            "%{name} is still looking for the disk it starts from. This can take minutes.",
            name
        )
    }

    /// Failed, for the reason the setup left, or else `otherwise`.
    fn failed(&self, otherwise: String) -> Status {
        Status::new(State::Failed, self.problem.clone().unwrap_or(otherwise))
    }

    fn pulling(&self, guest: Guest) -> Status {
        let Some(pulled) = self.pulled else {
            return Status::at(guest, Stage::Machine, t!("Starting"), None);
        };
        let total = guest.image_bytes();
        let detail = t!(
            "Downloading the virtual machine: %{have} of %{whole}",
            have = Size(pulled.min(total)),
            whole = Size(total)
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
        Status::at(guest, stage, message.said(), message.percent)
    }

    /// The guest's own installer reports no progress out here, but what it
    /// has written shows that it moves.
    fn installing(&self, guest: Guest) -> Status {
        let detail = match guest {
            Guest::Windows => t!("Windows is installing itself"),
            Guest::Macos => {
                t!("macOS needs you on its own screen, to install it and set it up")
            }
        };
        let detail = if self.disk < 100_000_000 {
            detail.to_owned()
        } else {
            t!(
                "%{detail}. %{size} on its disk so far",
                detail,
                size = Size(self.disk)
            )
        };
        Status::at(guest, Stage::Install, detail, None)
    }
}
