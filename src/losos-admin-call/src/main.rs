//! Runs one of the OS's own commands as root for an administrator who has
//! authenticated (docs/privileges.md).
//!
//!     losos-admin-call call <name> [<arg>...]
//!                         run the command <name> stands for, with this
//!                         one's standard input
//!     losos-admin-call serve <action> <command> <verb>...
//!                         one such call, on the socket that is standard
//!                         input: ask polkit about <action>, then run
//!                         <command> with the caller's arguments, the
//!                         first of which has to be one of the verbs
//!
//! `losos-system` covers what starting a unit can do. This is for the few
//! commands that also need something from the person, such as a VPN's
//! `WireGuard` file. Which commands there are is the image's to say
//! (nixos/modules/admin-call.nix): a caller names one and cannot bring
//! their own.

mod caller;
mod client;
mod request;
mod server;

use std::process::ExitCode;

use client::Client;
use losos_trace::Stderr;
use miette::{miette, Result};
use server::{Server, Service};

/// What the command line asks for.
enum Order {
    Call { name: String, args: Vec<String> },
    Serve(Service),
}

impl Order {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let usage = || {
            miette!(
                "usage: losos-admin-call call <name> [<arg>...]\n       \
                 losos-admin-call serve <action> <command> <verb>..."
            )
        };
        let (Some(verb), Some(first)) = (args.next(), args.next()) else {
            return Err(usage());
        };
        let rest: Vec<String> = args.collect();
        match (verb.as_str(), rest.as_slice()) {
            ("call", _) => Ok(Self::Call {
                name: first,
                args: rest,
            }),
            ("serve", [command, verbs @ ..]) if !verbs.is_empty() => Ok(Self::Serve(Service {
                action: first,
                command: command.clone(),
                verbs: verbs.to_vec(),
            })),
            _ => Err(usage()),
        }
    }

    fn run(self) -> Result<ExitCode> {
        match self {
            Self::Call { name, args } => Client::connect(&name)?.call(&args),
            Self::Serve(service) => {
                Server::from_stdin()?.serve(&service)?;
                Ok(ExitCode::SUCCESS)
            }
        }
    }
}

fn main() -> ExitCode {
    Stderr::init("info");
    match Order::parse(std::env::args().skip(1)).and_then(Order::run) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error:?}");
            ExitCode::FAILURE
        }
    }
}
