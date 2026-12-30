//! `losos-app-machine`: each Flatpak app apart from the rest of the computer,
//! under Flatpak's own sandbox or in a libkrun machine
//! (docs/flatpak-apps.md, docs/app-machines.md).
//!
//!     losos-app-machine flatpak <arguments>   what `flatpak` is on the host
//!     losos-app-machine portal <arguments>    what it is for Flatpak's portal
//!     losos-app-machine inside <arguments>    the first program around an app
//!     losos-app-machine x-server <folder>     the X server beside it
//!     losos-app-machine display <file>        says which its X server is
//!     losos-app-machine guest <arguments>     the first program in a machine
//!     losos-app-machine app <arguments>       `flatpak run` in the machine
//!     losos-app-machine caller <arguments>    who the machine's portal hears

use std::process::ExitCode;

use losos_app_machine::{Caller, Flatpak, Guest, Inside, Spawner, XServer};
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
        Some("portal") => Flatpak::from_environment()?.for_portal(&arguments.collect::<Vec<_>>()),
        Some("inside") => Inside::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("x-server") => XServer::main(&arguments.collect::<Vec<_>>()),
        Some("display") => XServer::display(&arguments.collect::<Vec<_>>()),
        Some("guest") => Guest::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("app") => Spawner::from_environment()?.main(&arguments.collect::<Vec<_>>()),
        Some("caller") => Caller::main(&arguments.collect::<Vec<_>>()),
        _ => {
            bail!("usage: losos-app-machine flatpak | portal | guest <arguments>");
        }
    }
}
