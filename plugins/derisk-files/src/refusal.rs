//! Why the image's copy is used instead.

use losos_plugin::Error;
use std::fmt;

/// What speaks against the Flatpak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A file the check needs is not there. Before the first download this is
    /// the usual answer.
    Missing(String),
    /// A file could not be read, looked at or written.
    Unreadable(String, String),
    /// Somebody other than root can change this.
    Changeable(String),
    /// What should be a directory is something else, such as a link.
    NotADirectory(String),
    /// Flatpak has no such remote, as at a first start without a network.
    NoRemote(String),
    /// Flatpak does not check the signatures of what this remote has.
    Unsigned(String),
    /// The remote's key is not the image's, or not the only one.
    OtherKey,
    /// The Flatpak was not installed from this remote.
    OtherRemote(String),
    /// This is not a commit's name.
    NoCommit(String),
    /// Built before the image's copy, or nobody knows when.
    Older,
    /// The manifest lacks this setting.
    Unset(String),
}

impl Refusal {
    /// What went wrong with the file at `path`.
    #[must_use]
    pub fn file(path: &str, error: &Error) -> Refusal {
        if error.is_not_found() {
            Refusal::Missing(path.to_owned())
        } else {
            Refusal::Unreadable(path.to_owned(), error.to_string())
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Missing(path) => write!(text, "{path} is missing"),
            Refusal::Unreadable(path, why) => write!(text, "{path}: {why}"),
            Refusal::Changeable(path) => write!(text, "not only root can change {path}"),
            Refusal::NotADirectory(path) => write!(text, "{path} is not a directory"),
            Refusal::NoRemote(remote) => write!(text, "there is no remote {remote}"),
            Refusal::Unsigned(remote) => {
                write!(
                    text,
                    "the signatures of the remote {remote} are not checked"
                )
            }
            Refusal::OtherKey => text.write_str("the remote's key is not the image's"),
            Refusal::OtherRemote(remote) => write!(text, "it is not from the remote {remote}"),
            Refusal::NoCommit(path) => write!(text, "{path} does not name a commit"),
            Refusal::Older => text.write_str("it is older than the image's copy"),
            Refusal::Unset(key) => write!(text, "the manifest does not say {key}"),
        }
    }
}

impl std::error::Error for Refusal {}
