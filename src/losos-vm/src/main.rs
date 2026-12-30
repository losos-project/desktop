//! A running machine's QEMU, for its unit and those that plug something into
//! it (nixos/modules/service-machine-unit.nix). Root's: nobody else reaches a
//! machine's monitor.
//!
//!     losos-vm stop <machine>                    ask it to shut down, and wait
//!     losos-vm plug-card <machine> <port> <mac>  give it a network card
//!     losos-vm unplug-card <machine> <port>      take that card back

#![forbid(unsafe_code)]

use std::time::Duration;

use losos_vm::{Card, Error, Monitor};
use miette::{IntoDiagnostic, Result, bail};

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // A machine started a moment ago may not have its monitor yet.
    let soon = |machine: &str| Monitor::soon(machine, Duration::from_secs(20)).into_diagnostic();
    match arguments[..] {
        ["stop", machine] => match Monitor::of(machine) {
            // Gone already.
            Err(Error::Monitor(_)) => Ok(()),
            monitor => {
                let off = monitor
                    .and_then(|monitor| monitor.power_down(Duration::from_secs(30)))
                    .into_diagnostic()?;
                if !off {
                    eprintln!("{machine} has not shut down within half a minute");
                }
                Ok(())
            }
        },
        ["plug-card", machine, port, mac] => soon(machine)?
            .plug_card(Card { port, mac })
            .into_diagnostic(),
        ["unplug-card", machine, port] => match Monitor::of(machine) {
            Err(Error::Monitor(_)) => Ok(()),
            monitor => monitor
                .and_then(|mut monitor| monitor.unplug_card(port))
                .into_diagnostic(),
        },
        _ => {
            bail!(
                "usage: losos-vm stop <machine> | plug-card <machine> <port> <mac> | unplug-card <machine> <port>"
            );
        }
    }
}
