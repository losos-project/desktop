//! Why a package did not open.

use std::io;

use losos_package_kinds::{Kind, System};
use losos_words::t;

/// What went wrong, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum Problem {
    #[error("{}", t!("It was not opened."))]
    Refused,
    #[error("{}", t!("It is %{kind}. No system here opens it. The Store may have the app.", kind = .0.words()))]
    Unsupported(Kind),
    #[error("{0}")]
    CannotRun(String),
    #[error("{}", t!("It needs macOS, and this computer uses PureDarwin for Mac apps."))]
    PureDarwin,
    #[error("{}", t!("%{name} was not set up: %{why}", name = .system.name(), why))]
    NotSetUp { system: System, why: String },
    #[error("{}: {why}", .system.name())]
    Guest { system: System, why: String },
    #[error("{}", t!("The file could not be read: %{why}", why = .0))]
    File(#[from] io::Error),
    #[error("{}", t!("It is not a file."))]
    NotAFile,
    #[error("{}", t!("It changed while it was being opened."))]
    Changed,
    #[error("{}", t!("The app that asked could not be told."))]
    Asker,
    #[error("{}", t!("The app has another question open."))]
    Busy,
}

impl Problem {
    /// The word for it that an app gets, which says nothing of the systems
    /// this person has.
    pub const fn reason(&self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Unsupported(_) | Self::NotAFile => "unsupported",
            Self::Busy => "busy",
            _ => "failed",
        }
    }

    /// Whether to tell the person, who knows what they refused.
    pub const fn is_news(&self) -> bool {
        !matches!(self, Self::Refused | Self::Asker | Self::Busy)
    }
}
