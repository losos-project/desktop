//! `losos-machine`: make, list, start, stop and remove machines.

use losos_libvirt::Connection;
use losos_machine::{Command, Creation, Machines, Store};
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
    // Looking needs no permission; managing machines may ask for a password.
    let read_only = matches!(command, Command::List);
    let connection = Connection::open(read_only).into_diagnostic()?;
    let machines = Machines {
        connection: &connection,
    };
    match command {
        Command::Create(args) => Creation::run(&Store::open(&connection)?, &args.into_spec()?),
        Command::List => machines.list(),
        Command::Start(name) => machines.start(&name),
        Command::Stop(name) => machines.stop(&name),
        Command::Kill(name) => machines.kill(&name),
        Command::Remove(name) => machines.remove(&name),
    }
}
