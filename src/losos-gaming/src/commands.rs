//! The commands, and the two that only look: `show` and `status`.

mod card;
mod create;
mod machine;

use std::path::Path;
use std::process::Command;

use miette::{bail, miette, IntoDiagnostic, WrapErr};

use card::BOUND;
use losos_gaming::domain;
use losos_gaming::reserve::Reservation;
use losos_machines::Machines;
use machine::keeper;

/// The functions the peripherals router keeps for the host.
const KEEP: &str = "/run/losos-passthrough/keep";

/// Runs the command that `args` names.
pub fn run(args: &[String]) -> miette::Result<()> {
    let sys = Path::new("/sys");
    let keep: Vec<String> = std::fs::read_to_string(KEEP)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();

    match args.first().map(String::as_str) {
        Some("gpus") => {
            card::gpus(sys, &keep, args);
            Ok(())
        }
        Some("reserve") => card::reserve(sys, &keep, args),
        Some("bind") => card::bind(sys, &keep),
        Some("create") => create::create(sys, args),
        Some(command @ ("start" | "ready" | "screen")) => machine::redefine(sys, command, args),
        Some("xml") => machine::print_xml(sys, args),
        Some("show") => show(),
        Some("status") => status(),
        _ => Err(miette!(
            "usage: losos-gaming gpus|reserve|bind|create|start|ready|screen|show|status|xml (see docs/gaming-machine.md)"
        )),
    }
}

/// Opens Looking Glass's window on the machine.
fn show() -> miette::Result<()> {
    let socket = keeper()?
        .screen(domain::NAME)
        .into_diagnostic()
        .wrap_err("the gaming machine shows no Looking Glass screen")?;
    let client = |program: &str, prefix: &[&str]| {
        Command::new(program)
            .args(prefix)
            .args([
                "-f",
                domain::SHARED,
                "-c",
                &socket,
                // Of a socket, not of an address.
                "-p",
                "0",
            ])
            .args([
                "win:title=Gaming",
                "win:autoResize=yes",
                "input:escapeKey=KEY_RIGHTCTRL",
            ])
            .status()
    };
    // Under GameMode, so focus mode (docs/focus-mode.md) holds the
    // host's background work while the window is open: the game is
    // in Windows, but its frames are copied here. Without GameMode
    // the window opens all the same.
    let status = match client("gamemoderun", &["looking-glass-client"]) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => client("looking-glass-client", &[]),
        other => other,
    }
    .into_diagnostic()?;
    if !status.success() {
        bail!("looking-glass-client exited with {status}");
    }
    Ok(())
}

/// Says which card is the machine's and whether it runs.
fn status() -> miette::Result<()> {
    match Reservation::read() {
        Some(address) => println!("Reserved for the gaming machine: {address}"),
        None => println!("No card is reserved for the gaming machine."),
    }
    match std::fs::read_to_string(BOUND) {
        Ok(bound) => println!(
            "On vfio-pci this boot: {}",
            bound.split_whitespace().collect::<Vec<_>>().join(", ")
        ),
        Err(_) => println!("Nothing was moved to vfio-pci this boot."),
    }
    let machines = Machines::look().into_diagnostic()?;
    match machines.named(domain::NAME).into_diagnostic()? {
        Some(machine) if machine.running => println!("The gaming machine is running."),
        Some(_) => println!("The gaming machine is shut off."),
        None => println!("There is no gaming machine."),
    }
    Ok(())
}
