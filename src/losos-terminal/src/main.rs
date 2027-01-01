//! The terminal's container (docs/terminal-container.md). Every shell that
//! the terminal opens is in it. `serve` keeps it, `inside` and `hold` are its
//! first two programs, and under any other name this is that command, which
//! runs on the computer.

mod caller;
mod config;
mod container;
mod files;
mod home;
mod host;
mod inside;
mod keeper;
mod links;
mod mounts;
mod person;
mod place;
mod request;
mod rules;
mod settings;
mod shell;
mod tool;
mod visitors;

use std::path::Path;
use std::process::ExitCode;

use miette::Result;
use tracing_subscriber::EnvFilter;

use crate::caller::Caller;
use crate::config::Config;
use crate::host::Host;
use crate::inside::Inside;
use crate::shell::Shell;

fn main() -> Result<ExitCode> {
    losos_words::Words::speak_environment();
    let level = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(level)
        .with_writer(std::io::stderr)
        .without_time()
        .init();
    let mut words = std::env::args();
    let name = words.next().unwrap_or_default();
    let name = Path::new(&name).file_name().unwrap_or_default();
    let words: Vec<String> = words.collect();
    if name != "losos-terminal" {
        return Caller::new(&name.to_string_lossy()).run(words);
    }
    match words.first().map(String::as_str) {
        Some("serve") => Host::new(Config::read()?)?.serve(),
        Some("inside") => Inside::new(Config::read()?)?.main(),
        Some("hold") => loop {
            std::thread::park();
        },
        Some("enter") => Shell::enter(&words[1..]),
        _ => Shell::new()?.open(&words),
    }
}
