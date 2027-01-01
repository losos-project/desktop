//! Ubuntu and Fedora on this computer, each a virtual machine of the
//! person's own whose apps open here (docs/linux-apps.md). What it can be
//! told to do is in `act.rs`; `ubuntu-app-support` and `fedora-app-support`
//! pass these orders on, and the units give those that nobody types.

mod act;
mod card;
mod engine;
mod helper;
mod image;
mod places;
mod power;
mod setup;
mod status;
mod system;
mod unit;

use std::process::ExitCode;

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
            "usage: linux-systems ubuntu|fedora \
             status|setup|start|stop|screen|files|install FILE|open ID [FILE]"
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
