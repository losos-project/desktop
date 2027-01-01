//! Avahi's D-Bus service with systemd-resolved behind it
//! (docs/peripherals.md, "In print dialogs"). CUPS and GTK look for printers
//! with Avahi alone, and resolved is what asks the local network here, so
//! this answers the questions those two have, and announces nothing.

mod answers;
mod call;
mod clients;
mod error;
mod question;
mod record;
mod resolved;
mod rhythm;
mod server;
mod service;
#[cfg(test)]
mod tests;
mod wait;

use std::process::ExitCode;

use losos_trace::Stderr;

use crate::server::Server;

fn main() -> ExitCode {
    // zbus warns of every name that is taken without an object server.
    Stderr::init("info,zbus=error");
    match Server::connect().and_then(Server::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "cannot answer for Avahi");
            ExitCode::FAILURE
        }
    }
}
