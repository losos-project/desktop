//! What Windows and macOS app support are doing, and their Start and Stop
//! (docs/windows-apps.md, docs/macos-apps.md).
//!
//!     losos-app-support GUEST status   what it is doing, as one line of JSON
//!     losos-app-support GUEST setup    set it up, or carry on with a setup
//!     losos-app-support GUEST ask      ask what to run, unless it is known
//!     losos-app-support GUEST answer ID  the answer given on the page
//!     losos-app-support GUEST choose   ask again, and set that up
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

use crate::{act::Act, choice::Choice, guest::Guest, status::Asked};

fn main() -> ExitCode {
    losos_words::Words::speak_environment();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let [guest, words @ ..] = args.as_slice() else {
        return usage();
    };
    let Some(guest) = Guest::named(guest) else {
        return usage();
    };
    let done = match words {
        ["status"] => {
            println!("{}", Asked::of(guest).json());
            Ok(())
        }
        ["ask"] => match Choice::ask(guest) {
            Ok(Some(system)) => {
                println!("{system}");
                Ok(())
            }
            // The person wants none, which is no error to tell.
            Ok(None) => return ExitCode::FAILURE,
            Err(why) => Err(why),
        },
        ["answer", id] => Choice::answer(guest, id).and_then(|goes_on| {
            if goes_on {
                Act::SetUp.obey(guest)
            } else {
                Ok(())
            }
        }),
        ["choose"] => Choice::forget(guest).and_then(|()| Act::SetUp.obey(guest)),
        [verb] => match Act::named(verb) {
            Some(act) => act.obey(guest),
            None => return usage(),
        },
        _ => return usage(),
    };
    match done {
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
         status|setup|ask|answer ID|choose|start|stop|screen|ready|wait|resume|room"
    );
    ExitCode::from(2)
}
