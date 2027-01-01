//! Decides at every start whether derisk may run from the installed Flatpak.
//!
//! Some of derisk's services run as root, so whoever can change those files is
//! root at the next start. `docs/lososd-plugins.md` has what speaks against a
//! Flatpak. Then there is no answer, which means the image's copy.

mod answer;
mod check;
mod keyring;
mod machine;
mod refusal;
mod remote;

pub use answer::Answer;
pub use check::Check;
pub use keyring::Keyring;
pub use machine::{Host, Machine};
pub use refusal::Refusal;
pub use remote::Remote;

use losos_plugin::{Plugin, Request, Response};

/// The plugin: one timer that runs once, at the start.
struct DeriskFiles;

impl Plugin for DeriskFiles {
    fn handle(_request: Request) -> Response {
        Response::error(404, "this plugin answers no requests")
    }

    fn tick(_timer: &str) {
        Answer::from_config().give(&Host);
    }
}

losos_plugin::export!(DeriskFiles);
