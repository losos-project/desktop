//! `losos-machine`: make, list, start, stop and remove machines.

use losos_machine::{Command, Creation, Machines};
use losos_machines::Keeper;
use miette::IntoDiagnostic;
use tracing_subscriber::EnvFilter;

fn main() -> miette::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .without_time()
        .with_target(false)
        .init();
    let command = Command::parse(std::env::args().skip(1))?;
    match command {
        Command::Create(args) => {
            let spec = args.into_spec()?;
            Creation::run(&Keeper::open().into_diagnostic()?, &spec)
        }
        // Looking needs no permission; managing machines may ask for a
        // password.
        Command::List => Machines::look()?.list(),
        Command::Start(name) => Machines::manage()?.start(&name),
        Command::Stop(name) => Machines::manage()?.stop(&name),
        Command::Kill(name) => Machines::manage()?.kill(&name),
        Command::Screen(name) => Machines::manage()?.screen(&name),
        Command::Remove(name) => Machines::manage()?.remove(&name),
        Command::Service(name) => Machines::mark_service(&name),
    }
}
