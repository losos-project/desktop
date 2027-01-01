//! The apps of the Android, Windows, macOS and other Apple guests, for the Store
//! (docs/store.md).
//! `command` has the command line.

mod android;
mod app;
mod appgallery;
mod apple;
mod command;
mod digest;
mod edition;
mod error;
mod fetch;
mod guest;
mod homebrew;
mod http;
mod icon;
mod install;
mod jar;
mod lead;
mod locale;
mod part;
mod play;
mod route;
mod scratch;
mod screenshot;
mod shelf;
mod signer;
mod sniff;
mod source;
#[cfg(test)]
mod tests;
mod tool;
mod winget;
mod words;

use std::process::ExitCode;

use crate::command::Command;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = Command::parse(&args) else {
        eprintln!(
            "usage: losos-catalogues fetch [SOURCE...] | search SOURCE WORDS | \
             about SOURCE ID | icon SOURCE ID | \
             screenshot SOURCE ADDRESS | install SOURCE ID | page SOURCE ID | route | proxy"
        );
        return ExitCode::from(2);
    };
    match command.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            error.exit()
        }
    }
}
