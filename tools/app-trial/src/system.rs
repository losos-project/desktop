//! Ubuntu's and Fedora's apps, in the machine that LosOS opens them in
//! (docs/linux-app-trial.md).

mod choice;
mod machine;
mod package;
mod trial;

pub use self::{choice::Choice, machine::Machine, trial::Stage};

use crate::Failure;

/// A Linux system that LosOS has app support for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Ubuntu,
    Fedora,
}

impl System {
    pub const fn all() -> [Self; 2] {
        [Self::Ubuntu, Self::Fedora]
    }

    pub fn named(name: &str) -> Result<Self, Failure> {
        let mut all = Self::all().into_iter();
        all.find(|system| system.name() == name)
            .ok_or_else(|| format!("LosOS has no app support for {name}").into())
    }

    /// Its name for files, and the start of its apps' IDs on the desktop.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ubuntu => "ubuntu",
            Self::Fedora => "fedora",
        }
    }

    /// The end of its packages' names, after the version.
    const fn endings(self) -> [&'static str; 2] {
        match self {
            Self::Ubuntu => ["_amd64.deb", "_all.deb"],
            Self::Fedora => [".x86_64.rpm", ".noarch.rpm"],
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Ubuntu => "deb",
            Self::Fedora => "rpm",
        }
    }
}
