//! The apps of the Android, Windows, macOS and other Apple guests, for the Store
//! (docs/store.md).
//!
//!     losos-catalogues fetch [SOURCE...]     download the lists of apps
//!     losos-catalogues search SOURCE WORDS   ask a store that has no list
//!     losos-catalogues about SOURCE ID       an app with all its details
//!     losos-catalogues icon SOURCE ID        the file its icon is in
//!     losos-catalogues screenshot SOURCE ADDRESS   the same for a screenshot
//!     losos-catalogues install SOURCE ID     put it into its guest
//!     losos-catalogues page SOURCE ID        open it in the guest's own store
//!     losos-catalogues route                 how it connects: direct or tor
//!
//! `search` and `about` print AppStream XML, the form `fetch` saves and
//! Flathub uses, so the Store reads every app the same way.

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
             screenshot SOURCE ADDRESS | install SOURCE ID | page SOURCE ID | route"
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
