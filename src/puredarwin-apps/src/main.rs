//! `PureDarwin`'s apps as this desktop's own (docs/macos-apps.md#puredarwin).
//! `darwin-app-server` runs in the machine and does what this asks.
//!
//!     puredarwin-apps watch     keep them in the app grid while the machine is on
//!     puredarwin-apps open ID   start one, and show its windows until it ends

use std::{io, path::Path, process::ExitCode};

use app_windows_machine::{Desktop, Machine};

/// What the command line asks for.
enum Order<'a> {
    Watch,
    Open(&'a str),
}

impl<'a> Order<'a> {
    fn parse(args: &'a [String]) -> Option<Self> {
        match args {
            [verb] if verb == "watch" => Some(Self::Watch),
            [verb, id] if verb == "open" => Some(Self::Open(id)),
            _ => None,
        }
    }

    fn obey(&self) -> io::Result<()> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        let sockets = Path::new(&runtime).join("puredarwin");
        let machine = Machine::new("PureDarwin", "puredarwin.service", &sockets);
        let desktop = Desktop::new(machine, "puredarwin", "puredarwin");
        match self {
            Self::Watch => desktop.watch(),
            Self::Open(id) => desktop.open(id),
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(order) = Order::parse(&args) else {
        eprintln!("usage: puredarwin-apps watch | open ID");
        return ExitCode::from(2);
    };
    match order.obey() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("puredarwin-apps: {why}");
            ExitCode::FAILURE
        }
    }
}
