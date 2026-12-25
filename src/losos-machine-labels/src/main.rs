//! losos-machine-labels: machines on libvirt's `default` network kept apart
//! by their colour label (docs/hypervisor.md, "Labels on the network").
//!
//! A red machine, the untrusted one, gets the host's DHCP and DNS and the
//! internet: not the host, the LAN, a LosOS box or any other machine. Any
//! other machine reaches the machines with its own label and the LosOS
//! boxes machine, and not the rest. libvirt runs this as a hook whenever a
//! machine starts or stops, with the machine's definition, its label in
//! pm's metadata, on stdin.
//!
//!     losos-machine-labels load      # load the table, its sets empty
//!     losos-machine-labels sync      # rebuild it from running machines
//!     losos-machine-labels refresh-arp # refresh registered ports' DHCP addresses
//!     losos-machine-labels hook DOMAIN OPERATION ...   # libvirt's qemu hook

mod domain;
mod hook;
mod leases;
mod lock;
mod nft;
mod sync;

use std::io::IsTerminal;
use std::process::ExitCode;

use hook::{hook, locked_hook};
use lock::with_lock;
use sync::{locked_arp, locked_load, locked_sync, refresh_arp, sync};
use tracing_subscriber::EnvFilter;

const USAGE: &str =
    "usage: losos-machine-labels load|sync|refresh-arp|hook DOMAIN OPERATION SUB-OPERATION EXTRA";

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> miette::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("load") => with_lock("locked-load", &[], &[]),
        Some("sync") => sync(),
        Some("refresh-arp") => refresh_arp(),
        Some("hook") if args.len() >= 3 => hook(&args[2]),
        Some("locked-load") => locked_load(),
        Some("locked-sync") if args.len() == 3 => locked_sync(&args[1], &args[2]),
        Some("locked-arp") if args.len() == 1 => locked_arp(),
        Some("locked-hook") if args.len() == 2 => locked_hook(&args[1]),
        _ => Err(miette::miette!(USAGE)),
    }
}
