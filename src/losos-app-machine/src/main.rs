//! `losos-app-machine`: each Flatpak app in a libkrun machine of its own
//! (docs/app-machines.md).
//!
//!     losos-app-machine flatpak <arguments>   what `flatpak` is on the host
//!     losos-app-machine guest <arguments>     the first program in a machine
//!     losos-app-machine app <arguments>       `flatpak run` in the machine
//!     losos-app-machine caller <arguments>    who the machine's portal hears

use std::process::ExitCode;

use losos_app_machine::{Caller, Flatpak, Guest, Spawner};
use miette::bail;
use tracing_subscriber::EnvFilter;

fn main() -> miette::Result<ExitCode> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .without_time()
        .with_target(false)
        .init();
    let mut arguments = std::env::args();
    match arguments.nth(1).as_deref() {
        Some("flatpak") => Flatpak::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("guest") => Guest::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("app") => Spawner::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("caller") => Caller::main(&arguments.collect::<Vec<_>>()),
        _ => {
            bail!("usage: losos-app-machine flatpak | guest | app | caller <arguments>");
        }
    }
}
