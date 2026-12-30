//! What can go wrong, in words the Store shows as they are.

use std::{io, path::PathBuf, process::ExitCode};

use crate::source::Platform;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} could not be reached: {1}")]
    Unreachable(String, String),
    /// The server answered, and said no.
    #[error("{0} refused the connection (HTTP {1})")]
    Refused(String, u16),
    /// The same through Tor, which many servers refuse.
    #[error("{0} refused the connection through Tor (HTTP {1})")]
    RefusedTor(String, u16),
    #[error("{0} sent more than the {1} MB expected")]
    TooLarge(String, u64),
    #[error("{0} does not use HTTPS")]
    NotSecure(String),
    #[error("{0} sent something unexpected: {1}")]
    Unexpected(&'static str, String),
    #[error("{0} is not signed with the key it should be")]
    Signature(&'static str),
    #[error("The download does not match its checksum and was deleted.")]
    Checksum,
    #[error("The download is not a signed Android app.")]
    NotSigned,
    /// The same app from another store has another maker's signature.
    #[error("This copy is not signed by the maker that signs it elsewhere, and was deleted.")]
    OtherSigner,
    #[error("{0} is not in {1}")]
    Unknown(String, &'static str),
    #[error("{0} has no version for this computer")]
    NoVersion(String),
    /// Paid, or with files that only Google Play's own app can put in place.
    #[error("This app has to be installed in Google Play itself.")]
    SignedInOnly,
    #[error("Google Play does not offer this app for the virtual Android phone here.")]
    NotForGuest,
    #[error("{0} is not set up")]
    NotSetUp(Platform),
    #[error("PureDarwin cannot open Mac apps.")]
    PureDarwin,
    #[error("{0} did not take it: {1}")]
    Guest(Platform, String),
    #[error("{0}: {1}")]
    File(PathBuf, io::Error),
    #[error("{0} did not run: {1}")]
    Tool(&'static str, String),
    #[error("This cannot be done with {0}")]
    Unsupported(&'static str),
}

impl Error {
    /// The Store offers to set the guest up on 3, and to open the guest's own
    /// store on 4.
    pub fn exit(&self) -> ExitCode {
        match self {
            Self::NotSetUp(_) => ExitCode::from(3),
            Self::SignedInOnly => ExitCode::from(4),
            _ => ExitCode::FAILURE,
        }
    }
}
