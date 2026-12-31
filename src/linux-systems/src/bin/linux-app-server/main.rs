//! The app server of a Linux system, which runs inside its machine
//! (docs/linux-apps.md): tells the PC which apps there are, starts them for
//! it, and installs its packages. Only the PC can reach it.
//! `linux-app-server stay APP...` runs APP until all it started has ended.

mod apps;
mod entry;
mod exec;
mod guest;
mod icon;
mod os;
mod sound;
mod stay;

use std::process::ExitCode;

use app_windows_machine::Server;

use crate::{guest::Linux, sound::Sound, stay::Stay};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let done = match args.split_first() {
        None => {
            // Apps are silent without it, and work.
            if let Err(why) = Sound::serve() {
                eprintln!("linux-app-server: sound: {why}");
            }
            Server::<Linux>::run()
        }
        Some((verb, app)) if verb == "stay" && !app.is_empty() => Stay::with(app),
        Some(_) => {
            eprintln!("usage: linux-app-server [stay APP...]");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("linux-app-server: {why}");
            ExitCode::FAILURE
        }
    }
}
