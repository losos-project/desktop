//! Opens apps for Windows and macOS as LosOS does, through its server inside
//! each system, and without it where that fails (docs/guest-app-trial.md). It
//! runs in the system itself, on GitHub's Windows and Mac runners.

mod client;
mod entry;
mod guest;
mod picture;
mod server;
mod stage;
mod watching;

use std::{path::Path, process::ExitCode};

use app_trial::Failure;

/// What this program is told to do.
struct Task;

impl Task {
    fn run(args: &[String]) -> Result<(), Failure> {
        let [server, out, packages @ ..] = args else {
            return Err("usage: guest-app-trial SERVER OUT PACKAGE...".into());
        };
        let guest = guest::System::here()?.guest();
        stage::Stage::set(guest, Path::new(server), Path::new(out))?.open_all(packages)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match Task::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("guest-app-trial: {failure}");
            ExitCode::FAILURE
        }
    }
}
