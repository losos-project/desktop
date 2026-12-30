//! Saves power on battery and goes back to full speed on AC
//! (docs/battery.md).
//!
//!     losos-power battery [--aspm] [--powertop <path>] [--intel <plane>=<mV>]...
//!                         [--amdgpu <mV>] [--ryzenadj <path> <offset>]
//!     losos-power ac
//!     losos-power status
//!
//! power.nix runs `battery` when the machine is on battery and `ac` when it
//! is not, as the start and the stop of one unit.

use std::path::{Path, PathBuf};

use losos_power::{Plane, Settings};
use losos_trace::Stderr;
use miette::{bail, miette, IntoDiagnostic};

const USAGE: &str = "usage: losos-power battery [--aspm] [--powertop <path>] \
[--intel <plane>=<mV>]... [--amdgpu <mV>] [--ryzenadj <path> <offset>] | ac | status";

fn main() -> miette::Result<()> {
    Stderr::init("info");

    // The tests of the OS run the program on a tree of its own.
    let root =
        std::env::var_os("LOSOS_POWER_ROOT").map_or_else(|| PathBuf::from("/"), PathBuf::from);

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("battery") => losos_power::battery(&root, &settings(&args[1..])?).into_diagnostic(),
        Some("ac") if args.len() == 1 => losos_power::ac(&root).into_diagnostic(),
        Some("status") if args.len() == 1 => {
            println!(
                "{}",
                if losos_power::active(&root) {
                    "battery"
                } else {
                    "ac"
                }
            );
            Ok(())
        }
        _ => {
            bail!("{USAGE}");
        }
    }
}

fn settings(args: &[String]) -> miette::Result<Settings> {
    let mut settings = Settings::default();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| miette!("{flag} needs a value\n{USAGE}"))
        };
        match flag.as_str() {
            "--aspm" => settings.aspm = true,
            "--powertop" => settings.powertop = Some(Path::new(value()?).to_owned()),
            "--intel" => {
                let spec = value()?;
                let (plane, mv) = spec
                    .split_once('=')
                    .and_then(|(p, mv)| Some((Plane::parse(p)?, mv.parse::<i32>().ok()?)))
                    .ok_or_else(|| miette!("--intel wants <plane>=<mV>, not {spec:?}"))?;
                settings.intel.push((plane, mv));
            }
            "--amdgpu" => {
                let mv = value()?;
                settings.amdgpu = Some(
                    mv.parse()
                        .map_err(|_| miette!("--amdgpu wants millivolts, not {mv:?}"))?,
                );
            }
            "--ryzenadj" => {
                let path = Path::new(value()?).to_owned();
                let offset = value()?;
                let offset = offset
                    .parse()
                    .map_err(|_| miette!("--ryzenadj wants an offset, not {offset:?}"))?;
                settings.ryzenadj = Some((path, offset));
            }
            other => {
                bail!("{other}: no such option\n{USAGE}");
            }
        }
    }
    Ok(settings)
}
