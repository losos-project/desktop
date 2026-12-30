//! `PureDarwin`'s apps as this desktop's own (docs/macos-apps.md#puredarwin).
//!
//!     puredarwin-apps watch     keep them in the app grid while the machine is on
//!     puredarwin-apps open ID   start one, and show its windows until it ends

use std::{io, process::ExitCode, thread, time::Duration};

use app_windows_entries::{self as entries, Places};
use puredarwin_apps::{Machine, Windows};

/// What the command line asks for.
enum Order<'a> {
    Watch,
    Open(&'a str),
}

impl<'a> Order<'a> {
    /// What the ids of its apps start with here, and their entries' files.
    const PREFIX: &'static str = "puredarwin";
    /// An app installed meanwhile is in the app grid this much later.
    const AGAIN: Duration = Duration::from_secs(30);
    /// How long a machine may take to start: without KVM, minutes.
    const PATIENCE: Duration = Duration::from_mins(10);

    fn parse(args: &'a [String]) -> Option<Self> {
        match args {
            [verb] if verb == "watch" => Some(Self::Watch),
            [verb, id] if verb == "open" => Some(Self::Open(id)),
            _ => None,
        }
    }

    fn obey(&self) -> io::Result<()> {
        match self {
            Self::Watch => Self::watch(&Machine::mine()),
            Self::Open(id) => Self::open(&Machine::mine(), id),
        }
    }

    /// Until the machine is off, over as many connections as it takes.
    fn watch(machine: &Machine) -> io::Result<()> {
        let places = Places::of_this_user().map_err(io::Error::other)?;
        let command = ["puredarwin".to_owned()];
        loop {
            let mut call = machine.wait(Duration::MAX)?;
            while let Ok(apps) = call.apps() {
                entries::sync(&places, Self::PREFIX, "PureDarwin", &command, &apps)
                    .map_err(io::Error::other)?;
                thread::sleep(Self::AGAIN);
            }
        }
    }

    fn open(machine: &Machine, id: &str) -> io::Result<()> {
        let call = machine.wait(Self::PATIENCE)?;
        let app = entries::app_id(Self::PREFIX, id);
        let windows = Windows::show(machine, &app)?;
        call.run(id, windows.port())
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
