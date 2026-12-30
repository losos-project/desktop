//! losos-machine-keeper: keeps the machines on this computer, and starts QEMU
//! for them (docs/hypervisor.md, "Who keeps the machines").
//!
//!     losos-machine-keeper serve             # org.losos.Machines
//!     losos-machine-keeper carry [NAME]...   # take over libvirt's, but these
//!     losos-machine-keeper resume            # start those that ran
//!     losos-machine-keeper tpm|tpm-ended INSTANCE  # a machine's TPM's unit
//!     losos-machine-keeper prepare|run|ready|stop|ended INSTANCE  # and its own

use std::{io::IsTerminal, process::ExitCode};

use losos_machine_keeper::{Keeper, Libvirt, Order, Service, Unit};
use miette::{IntoDiagnostic, miette};
use tracing_subscriber::EnvFilter;

/// The program.
struct Program;

impl Program {
    const USAGE: &'static str = "usage: losos-machine-keeper serve | carry [NAME]... | resume | \
                                 (prepare|run|ready|stop|ended|tpm|tpm-ended) \
                                 INSTANCE";

    fn run(words: &[&str]) -> miette::Result<()> {
        match words {
            ["serve"] => Service::serve().into_diagnostic(),
            ["carry", but @ ..] => Keeper::default()
                .carry(&Libvirt::default(), but)
                .into_diagnostic(),
            ["resume"] => Keeper::default().resume().into_diagnostic(),
            [part, instance] => {
                let unit = Unit::of(instance).into_diagnostic()?;
                match *part {
                    "prepare" => unit.prepare(),
                    "run" => Order::follow(&unit.order()),
                    "ready" => unit.ready(),
                    "stop" => unit.stop(),
                    "ended" => unit.ended(),
                    "tpm" => unit.prepare_tpm(),
                    "tpm-ended" => unit.tpm_ended(),
                    _ => return Err(miette!(Program::USAGE)),
                }
                .into_diagnostic()
            }
            _ => Err(miette!(Program::USAGE)),
        }
    }
}

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .without_time()
        .init();
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match Program::run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The journal is where it is read, a line for each cause.
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
