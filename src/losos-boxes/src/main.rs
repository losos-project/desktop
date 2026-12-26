//! Offers the LosOS boxes on the local network as applications.
//!
//!     losos-boxes watch [--terminal]  keep an entry per box in the app list
//!     losos-boxes list                print the boxes found in a few seconds
//!     losos-boxes clear               remove the entries `watch` wrote
//!     losos-boxes terminal <url>      sign in to a box when needed, then open it
//!     losos-boxes search <text>       find text in the files and Git of the
//!                                     boxes `losos` is signed in to, as JSON
//!     losos-boxes route               pass the other machines' connections
//!                                     to a box on (the LosOS boxes machine)
//!     losos-boxes relay               let the LosOS boxes machine use this
//!                                     host's resolved, name its boxes and
//!                                     have its keyring's password
//!     losos-boxes wake <machine>      start the LosOS boxes machine when a
//!                                     box shows up
//!     losos-boxes keyring-password    print the keyring's password the
//!                                     host keeps for this machine
//!     losos-boxes paired yes|no       report to the host whether a box is
//!                                     reachable through its edge
//!
//! `watch` is a user service in the LosOS boxes machine
//! (nixos/guest/boxes.nix). It browses `_losos._tcp` and `_workstation._tcp`
//! through systemd-resolved and writes a `.desktop` file for each box into
//! the user's applications directory, which the machine's `losos-guest-run`
//! lists for the host's desktop. `terminal` is what those entries run in
//! derisk-terminal. The machine has no mDNS of its own, so the resolved it
//! browses through is the host's: `LOSOS_BOXES_RESOLVE` names the socket
//! that reaches it, and `relay`, a service on the host
//! (nixos/modules/losos-boxes.nix), is the other end.
//!
//! The other machines reach a box through the LosOS boxes machine too.
//! `route`, a system service there, finds the boxes the same way, tells the
//! host's relay their names, and the relay has the host's DNS for machines
//! answer those names with the LosOS boxes machine's address. `route` then
//! passes each connection on ports 80 and 443 to the box its `Host` header
//! or TLS server name asks for, and refuses any other name.

mod away;
mod boxes_machine;
mod discover;
mod entries;
mod keyring;
mod losos;
mod paired;
mod relay;
mod resolver;
mod router;
mod wake;
mod watch;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use losos_boxes::Opens;
use miette::miette;
use tracing_subscriber::EnvFilter;

use self::entries::{clear, entries_dir};
use self::losos::{search, terminal};
use self::relay::relay;
use self::router::route;
use self::watch::{list, watch};

fn main() -> ExitCode {
    // stderr, which is the journal for a service.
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
        Some("watch") => match args.get(1).map(String::as_str) {
            None => entries_dir().and_then(|dir| watch(&dir, Opens::AdminPages)),
            Some("--terminal") => entries_dir().and_then(|dir| watch(&dir, Opens::Terminal)),
            Some(_) => Err(miette!("usage: losos-boxes watch [--terminal]")),
        },
        Some("relay") => relay(),
        Some("wake") => match args.get(1) {
            Some(machine) => wake::wake(machine),
            None => Err(miette!("usage: losos-boxes wake <machine>")),
        },
        Some("keyring-password") => keyring::print(),
        // The watcher's poll reports this itself; the subcommand lets a test
        // report it without one (nixos/tests/machines.nix).
        Some("paired") => match args.get(1).map(String::as_str) {
            Some("yes") => paired::report(true),
            Some("no") => paired::report(false),
            _ => Err(miette!("usage: losos-boxes paired yes|no")),
        },
        Some("route") => route(),
        Some("list") => list(),
        Some("clear") => entries_dir().and_then(|dir| clear(&dir)),
        Some("terminal") => match args.get(1) {
            Some(url) => return terminal(url),
            None => Err(miette!("usage: losos-boxes terminal <url>")),
        },
        Some("search") => match &args[1..] {
            [text] => search(text),
            _ => Err(miette!("usage: losos-boxes search <text>")),
        },
        _ => Err(miette!(
            "usage: losos-boxes watch [--terminal] | list | clear | terminal <url> | search <text> | route | relay | wake <machine> | keyring-password | paired yes|no"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}
