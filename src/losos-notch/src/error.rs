//! What can go wrong, in words for the journal.

use std::{io, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not set: systemd sets it for the unit")]
    NoFolder(&'static str),
    #[error("{0} did not run: {1}")]
    Tool(&'static str, String),
    #[error("SearXNG did not start")]
    NotStarted,
    #[error("SearXNG did not answer: {0}")]
    NoAnswer(String),
    /// Without a network, or with every engine refusing.
    #[error("The search engines answered nothing, so this is tried again later: {0}")]
    NothingFound(String),
    #[error("None of the pictures could be downloaded, so this is tried again later.")]
    NoPictures,
    #[error("{0}: {1}")]
    File(PathBuf, io::Error),
}
