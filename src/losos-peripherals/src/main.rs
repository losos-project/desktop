//! Moves USB devices into the machines that drive them.
//!
//!     losos-peripherals keep [--out /run/losos-passthrough/keep] [--online <file>]
//!     losos-peripherals serve --config <file>
//!     losos-peripherals usb-machine
//!     losos-peripherals receiver
//!     losos-peripherals bluetooth-machine --bus-config <file>
//!     losos-peripherals forward --port <vsock port> --to <socket>
//!     losos-peripherals camera-machine
//!     losos-peripherals cameras --dir <directory>
//!     losos-peripherals bluetoothctl [<argument>...]
//!
//! `keep` runs at every boot before any controller is passed through and
//! writes the PCI functions the host must keep, and with `--online` those of
//! the USB machine that stays on. `serve` is the host's
//! router. `usb-machine`, `receiver` and `bluetooth-machine` are the
//! machines' halves, each a machine's PID 1 (lib.rs). `bluetoothctl` is
//! the host's bluetoothctl, which asks the router to run it in the
//! Bluetooth machine. `forward` is a NixOS disposable machine's, which
//! lets the host reach its sound server or CUPS, and `camera-machine` a
//! camera machine's, which streams its camera to the host; `cameras` is
//! the host's, which makes a camera apps can open of each.

use std::path::{Path, PathBuf};

use losos_trace::Stderr;
use miette::{bail, IntoDiagnostic, WrapErr};

use losos_peripherals::drivers::Drivers;
use losos_peripherals::keep::{List, Online};
use losos_peripherals::{camera, guest, host, keep};

fn main() -> miette::Result<()> {
    // stderr: the journal for the router, the serial console in a machine.
    Stderr::init("info");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };

    match args.first().map(String::as_str) {
        Some("keep") => {
            let out = flag("--out").unwrap_or_else(|| "/run/losos-passthrough/keep".into());
            let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").into_diagnostic()?;
            let kept = keep::kept(Path::new("/sys"), &mountinfo);
            for function in &kept {
                tracing::info!(function, "kept on the host");
            }
            if let Some(online) = flag("--online") {
                let mut drivers = Drivers::default();
                let stays = Online::find(Path::new("/sys"), &kept, |device| drivers.route(device));
                for function in stays.controllers() {
                    tracing::info!(function, "for the USB machine that stays on");
                }
                List::new(stays.controllers())
                    .write(&online)
                    .into_diagnostic()
                    .wrap_err_with(|| format!("cannot write {}", online.display()))?;
            }
            List::new(&kept)
                .write(&out)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot write {}", out.display()))
        }
        Some("serve") => {
            let Some(config) = flag("--config") else {
                bail!("usage: losos-peripherals serve --config <file>");
            };
            let config: host::Config = std::fs::read(&config)
                .into_diagnostic()
                .and_then(|b| serde_json::from_slice(&b).into_diagnostic())
                .wrap_err_with(|| format!("cannot read {}", config.display()))?;
            host::serve(config).into_diagnostic()
        }
        Some("usb-machine") => guest::usb_machine().into_diagnostic(),
        Some("receiver") => guest::receiver().into_diagnostic(),
        Some("bluetooth-machine") => {
            let Some(bus) = flag("--bus-config") else {
                bail!("usage: losos-peripherals bluetooth-machine --bus-config <file>");
            };
            guest::bluetooth_machine(&bus).into_diagnostic()
        }
        Some("forward") => {
            let (Some(port), Some(to)) = (
                flag("--port").and_then(|p| p.to_str()?.parse::<u32>().ok()),
                flag("--to"),
            ) else {
                bail!("usage: losos-peripherals forward --port <vsock port> --to <socket>");
            };
            guest::forward(port, &to).into_diagnostic()
        }
        Some("camera-machine") => guest::camera_machine().into_diagnostic(),
        Some("cameras") => {
            let Some(dir) = flag("--dir") else {
                bail!("usage: losos-peripherals cameras --dir <directory>");
            };
            camera::cameras(&dir).into_diagnostic()
        }
        Some("bluetoothctl") => {
            let control = std::env::var_os("LOSOS_PERIPHERALS_CONTROL")
                .map_or_else(|| "/run/losos-peripherals/control".into(), PathBuf::from);
            let status = host::bluetoothctl_client(&control, args[1..].to_vec())
                .into_diagnostic()
                .wrap_err("cannot reach the Bluetooth machine")?;
            std::process::exit(status)
        }
        _ => {
            bail!(
                "usage: losos-peripherals keep|serve|usb-machine|receiver|bluetooth-machine|\
                 forward|camera-machine|cameras|bluetoothctl"
            );
        }
    }
}
