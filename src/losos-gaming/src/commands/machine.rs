//! The machine as this host makes it now, and who keeps it.

use std::path::Path;

use losos_gaming::domain::{self, Os, Screen, Spec};
use losos_gaming::host;
use losos_machines::{Keeper, Kept};
use miette::{bail, miette, IntoDiagnostic};

use super::card::BOUND;

/// `start`, `ready` and `screen`: defines the machine again, changed as
/// `command` asks.
pub(super) fn redefine(sys: &Path, command: &str, args: &[String]) -> miette::Result<()> {
    let kept = Kept::default()
        .definition(domain::NAME)
        .into_diagnostic()?
        .ok_or_else(|| miette!("there is no gaming machine; `losos-gaming create` makes one"))?;
    let recorded = domain::recorded(&kept);
    let os = recorded.os.unwrap_or(Os::Windows);
    let mut screen = recorded.screen.unwrap_or(Screen::LookingGlass);
    let mut installing = recorded.installing.unwrap_or(false);
    match command {
        "ready" => installing = false,
        "screen" => {
            let v = args
                .get(1)
                .ok_or_else(|| miette!("usage: losos-gaming screen looking-glass|monitor"))?;
            screen = Screen::parse(v).ok_or_else(|| miette!("no screen called {v}"))?;
            if os == Os::Linux && screen != Screen::Monitor {
                bail!("the Linux machine draws on a screen plugged into the card, so its screen is monitor");
            }
        }
        _ => {}
    }
    let media = if installing {
        installed_media()?
    } else {
        Vec::new()
    };
    define(&spec(sys, os, screen, installing, media)?)?;
    if command == "ready" {
        let keeper = keeper()?;
        for disk in installed_media()? {
            keeper.delete_disk(&disk).into_diagnostic()?;
        }
    }
    if command == "start" {
        keeper()?.start(domain::NAME).into_diagnostic()?;
        if installing && os == Os::Linux {
            println!("Started. Ubuntu sets itself up and powers off, which takes a while; the Machines app shows it. Then `losos-gaming ready`, and `losos-gaming start` again.");
        } else if screen == Screen::Monitor {
            println!("Started. Both Ctrl keys at once move the keyboard and pointer between the machine and the desktop.");
        }
    }
    Ok(())
}

/// `xml`: what `start` would define, for a look before it does, and for
/// the VM test, whose host has no KVM to define it on.
pub(super) fn print_xml(sys: &Path, args: &[String]) -> miette::Result<()> {
    let os = if args.iter().any(|a| a == "--linux") {
        Os::Linux
    } else {
        Os::Windows
    };
    let screen = match args.get(1).filter(|a| !a.starts_with("--")) {
        Some(v) => Screen::parse(v).ok_or_else(|| miette!("no screen called {v}"))?,
        None if os == Os::Linux => Screen::Monitor,
        None => Screen::LookingGlass,
    };
    let installing = args.iter().any(|a| a == "--installing");
    let media = if installing {
        vec!["losos-gaming-cd0.iso".to_owned()]
    } else {
        Vec::new()
    };
    print!(
        "{}",
        domain::xml(&spec(sys, os, screen, installing, media)?)
    );
    Ok(())
}

/// The CDs `create` copied in.
fn installed_media() -> miette::Result<Vec<String>> {
    let disks = keeper()?.disks().into_diagnostic()?;
    let mut media: Vec<String> = disks
        .into_iter()
        .map(|(name, _)| name)
        .filter(|v| {
            v.strip_suffix(".iso")
                .is_some_and(|name| name.starts_with("losos-gaming-cd"))
        })
        .collect();
    media.sort();
    Ok(media)
}

/// The machine as this host and what is plugged in now make it.
pub(super) fn spec(
    sys: &Path,
    os: Os,
    screen: Screen,
    installing: bool,
    media: Vec<String>,
) -> miette::Result<Spec> {
    let functions: Vec<String> = std::fs::read_to_string(BOUND)
        .map_err(|_| {
            miette!(
                "no graphics card was moved to vfio-pci this boot: reserve one with \
                 `losos-system start losos-gaming-reserve@<address>`, and restart \
                 (`losos-gaming gpus` lists them)"
            )
        })?
        .lines()
        .map(str::to_owned)
        .collect();
    let meminfo = std::fs::read_to_string("/proc/meminfo").into_diagnostic()?;
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").into_diagnostic()?;
    let (cores, threads, amd) = host::processor(sys, &cpuinfo);
    Ok(Spec {
        os,
        memory_mib: host::memory_mib(&meminfo),
        cores,
        threads,
        amd,
        functions,
        pads: host::pads(sys),
        inputs: match screen {
            Screen::Monitor => host::inputs(Path::new("/dev/input/by-id")),
            Screen::LookingGlass => Vec::new(),
        },
        screen,
        installing,
        media,
    })
}

/// Keeps the machine from `spec`, over the one there is, for its next start.
/// A part of the computer that it did not have before takes a password.
pub(super) fn define(spec: &Spec) -> miette::Result<()> {
    keeper()?.define(&domain::xml(spec)).into_diagnostic()
}

/// Who keeps the machines and their disks.
pub(super) fn keeper() -> miette::Result<Keeper> {
    Keeper::open().into_diagnostic()
}
