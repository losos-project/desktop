//! Starts the LosOS boxes machine for remembered away boxes or LAN discovery.
//!
//! The machine is made at the first boot (modules/losos-boxes.nix) but not
//! started then. An unpaired machine waits for a box on the host's network;
//! a machine that remembers an away box starts at the next boot without
//! waiting for LAN discovery. `wake`, a service on the host, browses for boxes
//! through the host's resolved, as the machine itself does through the relay,
//! and starts the machine the first time one answers.

use losos_machines::Machines;
use miette::{bail, miette, IntoDiagnostic, Result};
use tracing::info;

use losos_boxes::Change;

use super::discover::run;

/// Starts a machine with remembered away boxes immediately; otherwise browses
/// until a box shows up. Does nothing if it is gone or already running.
pub fn wake(machine: &str) -> Result<()> {
    let machines = Machines::manage().into_diagnostic()?;
    let Some(found) = machines.named(machine).into_diagnostic()? else {
        info!(%machine, "no such machine; nothing to start");
        return Ok(());
    };
    if found.running {
        info!(%machine, "already started");
        return Ok(());
    }
    if super::paired::is_paired(&found)? {
        info!(%machine, "remembered away boxes; starting the machine");
        return machines.start(machine).into_diagnostic();
    }
    info!(%machine, "waiting for a LosOS box");
    let mut started = false;
    // run() ends at the first error apply returns, which is how this stops
    // browsing once the machine is up.
    let outcome = run(None, |change| {
        let Change::Write(found) = change else {
            return Ok(());
        };
        info!(host = %found.host, %machine, "a box is here: starting the machine");
        start(machine)?;
        started = true;
        Err(miette!("started"))
    });
    match outcome {
        _ if started => Ok(()),
        Err(e) => Err(e),
        // resolved stopped browsing; the service starts over.
        Ok(_) => {
            bail!("resolved stopped browsing before a box showed up");
        }
    }
}

/// Starts it, over a connection of its own: a box may be hours in coming, and
/// libvirt restarted since.
fn start(machine: &str) -> Result<()> {
    Machines::manage()
        .and_then(|machines| machines.start(machine))
        .into_diagnostic()
}
