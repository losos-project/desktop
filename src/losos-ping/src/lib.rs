//! Counts a LosOS Desktop, if its person turned that on (docs/pings.md).
//!
//! The service signs tokens for the next days without seeing them. A day's
//! token is sent with `PING` and answered with `PONG`: the service can tell
//! that it signed the token, but not when or for whom.

mod batch;
mod choice;
mod service;
mod tokens;

pub use batch::{Batch, Key};
pub use choice::Choice;
pub use service::{Https, Service};
pub use tokens::Tokens;
