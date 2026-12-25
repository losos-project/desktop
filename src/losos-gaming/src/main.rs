//! The gaming machine: a Windows machine, or an Ubuntu one for Fortnite,
//! with a graphics card of its own.
//!
//!     losos-gaming gpus [--json]
//!     losos-gaming reserve <address>|none        (root)
//!     losos-gaming bind                          (root, at boot)
//!     losos-gaming create --cd <windows.iso> [--cd <more.iso>] [--disk-gib <n>] [--screen looking-glass|monitor]
//!     losos-gaming create --linux [--disk-gib <n>]
//!     losos-gaming start | ready | screen <looking-glass|monitor> | show | status
//!     losos-gaming xml [looking-glass|monitor] [--installing] [--linux]
//!
//! `reserve` records which card the machine gets from the next boot on,
//! and `bind` moves it to vfio-pci at every boot before any host driver
//! sees it (gaming.nix runs both as units). The rest is the person's:
//! `create` defines the machine with Windows' CD in it, `start` defines it
//! again with the keyboards, pointers and game pads plugged in now and
//! starts it, `ready` takes the CD and the installer's emulated screen out
//! once Windows has the card's driver, and `show` opens Looking Glass's
//! window on it. `create --linux` instead downloads Ubuntu's cloud image,
//! which provisions itself at its first start and powers off, ready for
//! `ready` and `start`, with Epic's launcher on the card's screen.

use std::io::IsTerminal;

use tracing_subscriber::EnvFilter;

mod commands;

fn main() -> miette::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    commands::run(&args)
}
