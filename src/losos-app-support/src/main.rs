//! What Windows and macOS app support are doing, and their Start and Stop
//! (docs/windows-apps.md, docs/macos-apps.md).
//!
//!     losos-app-support GUEST status   what it is doing, as one line of JSON
//!     losos-app-support GUEST setup    set it up, or carry on with a setup
//!     losos-app-support GUEST start    start it, and wait until its apps open
//!     losos-app-support GUEST stop     shut it down
//!     losos-app-support GUEST screen   show its own screen in a window
//!     losos-app-support GUEST ready    whether its app server answers
//!     losos-app-support GUEST wait     wait until it does
//!     losos-app-support GUEST resume   go on with a setup a restart cut off
//!     losos-app-support GUEST room     whether a new one fits on the disk
//!
//! `windows-app-support` and `macos-app-support` pass these on, and derisk's
//! Windows and macOS apps draw what `status` says.

mod act;
mod choice;
mod guest;
mod message;
mod monitor;
mod observe;
mod picture;
mod places;
mod puredarwin;
mod room;
mod screen;
mod server;
mod sign;
mod size;
mod stage;
mod status;
mod tool;

use std::process::ExitCode;

use crate::{act::Act, guest::Guest, status::Status};

fn main() -> ExitCode {
    losos_words::Words::speak_environment();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [guest, verb] = args.as_slice() else {
        return usage();
    };
    let Some(guest) = Guest::named(guest) else {
        return usage();
    };
    if verb == "status" {
        println!("{}", Status::of(guest).json());
        return ExitCode::SUCCESS;
    }
    let Some(act) = Act::named(verb) else {
        return usage();
    };
    match act.obey(guest) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{}: {why}", guest.command());
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: losos-app-support windows|macos \
         status|setup|start|stop|screen|ready|wait|resume|room"
    );
    ExitCode::from(2)
}
