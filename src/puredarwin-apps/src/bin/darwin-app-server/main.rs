//! `PureDarwin`'s app server, which runs inside it (docs/macos-apps.md#puredarwin).
//!
//! It tells the PC which apps there are, and starts the one it is asked for
//! under waypipe, which sends the app's windows to the PC instead of
//! `PureDarwin`'s own desktop. Only the PC can reach it.

mod apps;
mod bundle;
mod guest;
mod icon;

use std::process::ExitCode;

use app_windows_machine::Server;

use crate::guest::PureDarwin;

fn main() -> ExitCode {
    match Server::<PureDarwin>::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("darwin-app-server: {why}");
            ExitCode::FAILURE
        }
    }
}
