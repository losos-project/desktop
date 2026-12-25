//! Runs a command in one of the OS's own machines as if it ran on the host.
//!
//!     losos-vm-call serve <port> <command> [<arg>...]
//!                                     in a machine: run <command> for each
//!                                     call from the host on vsock <port>
//!     losos-vm-call relay <config>    on the host: let the calls <config>
//!                                     lists through, each to whom it allows
//!     losos-vm-call call <name> [<arg>...]
//!                                     on the host: make a call, as if
//!                                     <name>'s command ran here
//!
//! The OS keeps parts of itself in machines of their own (docs/service-machines.md):
//! the network's hardware and NetworkManager in the network machine, for
//! one. The host's programs still ask for those parts by their usual
//! commands, so `nmcli` on the host is `losos-vm-call call nmcli`, and
//! derisk's Network pages, Danube's captive portal watch and a person typing
//! `nmcli` in a terminal reach the NetworkManager that has the Wi-Fi card
//! without knowing it lives elsewhere. The command's arguments, standard
//! input and output, and exit status go across; nothing else does.
//!
//! A machine takes calls only from the host and only from a vsock port
//! below 1024, which only root on the host can call from. The relay is that
//! root: it listens on a socket in /run/losos-vm-call for each call, asks
//! the kernel who connected, and lets through the people the call allows.

mod call;
mod peer;
mod privileged;
mod relay;
mod serve;

use std::io::{self, IsTerminal};
use std::path::Path;
use std::process::ExitCode;

use miette::{miette, IntoDiagnostic, WrapErr};
use tracing_subscriber::EnvFilter;

use call::call;
use relay::relay;
use serve::serve;

fn main() -> ExitCode {
    // stderr, which is the journal for a service. A caller's stderr is the
    // command's, so `call` logs nothing unless asked.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .without_time()
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("call") if args.len() >= 2 => match call(&args[1], &args[2..]) {
            Ok(code) => return ExitCode::from(u8::try_from(code).unwrap_or(1)),
            Err(e) => Err(e),
        },
        Some("serve") if args.len() >= 3 => args[1]
            .parse::<u32>()
            .into_diagnostic()
            .wrap_err("the port is a number")
            .and_then(|port| serve(port, &args[2], &args[3..])),
        Some("relay") if args.len() == 2 => relay(Path::new(&args[1])),
        _ => Err(miette!(
            "usage: losos-vm-call serve <port> <command> [<arg>...]\n       \
             losos-vm-call relay <config>\n       \
             losos-vm-call call <name> [<arg>...]"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:?}");
            ExitCode::FAILURE
        }
    }
}
