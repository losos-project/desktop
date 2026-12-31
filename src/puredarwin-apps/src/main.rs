//! `PureDarwin`'s apps as this desktop's own (docs/macos-apps.md#puredarwin).
//! `darwin-app-server` runs in the machine and does what this asks.

use std::{io, path::Path, process::ExitCode};

use app_windows_machine::{Desktop, Machine};

/// What the command line asks for.
enum Order<'a> {
    /// Keep them in the app grid while the machine is on.
    Watch,
    /// Start one, with a file of the machine's if there is one, and show its
    /// windows until it ends.
    Open(&'a str, Option<&'a str>),
    /// The machine's files, as SFTP on standard input and output.
    Files,
}

impl<'a> Order<'a> {
    fn parse(args: &'a [String]) -> Option<Self> {
        match args {
            [verb] if verb == "watch" => Some(Self::Watch),
            [verb, id] if verb == "open" => Some(Self::Open(id, None)),
            [verb, id, file] if verb == "open" => Some(Self::Open(id, Some(file))),
            // sshfs adds what it would tell ssh.
            [verb, ..] if verb == "files" => Some(Self::Files),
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
            Self::Open(id, file) => desktop.open(id, *file),
            Self::Files => desktop.files(),
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(order) = Order::parse(&args) else {
        eprintln!("usage: puredarwin-apps watch | files | open ID [FILE]");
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
