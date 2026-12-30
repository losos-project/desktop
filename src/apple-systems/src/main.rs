//! Apple's systems on this computer, without a virtual machine
//! (docs/apple-systems.md).
//!
//!     apple-systems SYSTEM status         what it is doing, as a line of JSON
//!     apple-systems SYSTEM setup          download it and unpack it
//!     apple-systems SYSTEM start          start it, and wait for its screen
//!     apple-systems SYSTEM stop           stop it
//!     apple-systems SYSTEM screen         show its screen in a window
//!     apple-systems SYSTEM install FILE   install an app from an .ipa
//!     apple-systems SYSTEM open-url URL   open a link in it
//!
//! `ios-app-support` and the others like it pass these on. The units run
//! three more: `prepare` is the setup, `run` the system, and `kernel` what
//! `run` starts in the system's own network.

mod act;
mod archive;
mod fetch;
mod firmware;
mod guest_files;
mod installer;
mod kernel;
mod licence;
mod network;
mod panel;
mod places;
mod range;
mod screen;
mod setup;
mod size;
mod status;
mod system;
mod tool;
mod unit;

use std::process::ExitCode;

use crate::{act::Act, status::Status, system::System};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (system, rest) = match args.split_first() {
        Some((name, rest)) => (System::named(name), rest),
        None => (None, args.as_slice()),
    };
    let Some(system) = system else {
        return usage();
    };
    if rest == ["status"] {
        println!("{}", Status::of(system).json());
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

fn usage() -> ExitCode {
    eprintln!(
        "usage: apple-systems ios|ipados|watchos \
         status|setup|start|stop|screen|install FILE|open-url URL"
    );
    ExitCode::from(2)
}
