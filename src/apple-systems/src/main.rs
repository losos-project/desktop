//! Apple's systems on this computer, without a virtual machine
//! (docs/apple-systems.md). What it can be told to do is in `act.rs`;
//! `ios-app-support` and the others like it pass these orders on, and the
//! units give those that nobody types.

mod act;
mod archive;
mod fetch;
mod firmware;
mod graphics;
mod guest_files;
mod helpers;
mod installer;
mod kernel;
mod licence;
mod mac_apps;
mod mac_files;
mod network;
mod panel;
mod places;
mod screen;
mod setup;
mod status;
mod system;
mod tv_files;
mod unit;

use std::process::ExitCode;

use app_support_common::{range, size, tool};

use crate::{act::Act, status::Seen, system::System};

fn main() -> ExitCode {
    losos_words::Words::speak_environment();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (system, rest) = match args.split_first() {
        Some((name, rest)) => (System::named(name), rest),
        None => (None, args.as_slice()),
    };
    let usage = || {
        eprintln!(
            "usage: apple-systems ios|ipados|watchos|tvos|homeview|macos-arm64 \
             status|setup|answer ID|start|stop|screen|install FILE|open-url URL"
        );
        ExitCode::from(2)
    };
    let Some(system) = system else {
        return usage();
    };
    if rest == ["status"] {
        println!("{}", Seen::of(system).status(system).json());
        return ExitCode::SUCCESS;
    }
    let Some(act) = Act::named(rest) else {
        return usage();
    };
    match act.obey(system) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{}: {why}", system.command());
            ExitCode::FAILURE
        }
    }
}
