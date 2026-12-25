//! Focus mode: while a game, or an editor for 3D, video or music, is open,
//! what the desktop runs in the background waits (docs/focus-mode.md).
//!
//!     losos-focus start [<unit>...] | stop | status   (the person, or GameMode)
//!     losos-focus system pause <unit>...              (root, losos-focus@.service)
//!     losos-focus system hold <user>                  (root, losos-focus@.service)
//!     losos-focus system resume                       (root, losos-focus@.service)
//!
//! GameMode runs `start` when the first program asks it for focus and
//! `stop` when the last one has gone (focus.nix). `start` freezes the
//! person's background.slice, stops the person's units it is given, and
//! starts losos-focus@<user>.service, which does the same for the system:
//! it freezes losos-background.slice and stops its units, Ollama's among
//! them, whose memory a game wants. `stop` and `resume` undo it.
//!
//! The units stopped are mostly the timers of the work in the slices:
//! systemd refuses to start a unit in a frozen slice, so a timer firing
//! mid-game would fail its run. Stopped, it fires again once started, at
//! once for one that counts from its last run or keeps a stamp.

mod system;
mod units;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

use miette::{bail, miette};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use system::{hold, system_resume, STOPPED, SYSTEM_SLICE};
use units::{pause, resume, state, systemctl};

/// systemd's own slice for a person's background work; focus.nix moves
/// their indexer, backups and watchers into it.
const USER_SLICE: &str = "background.slice";

fn main() -> miette::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["start", units @ ..] => start(units),
        ["stop"] => stop(),
        ["status"] => status(),
        ["system", "pause", units @ ..] => pause(&[], SYSTEM_SLICE, units, Path::new(STOPPED)),
        ["system", "hold", user] => hold(user),
        ["system", "resume"] => system_resume(),
        _ => bail!(
            "usage: losos-focus start [<unit>...] | stop | status\n       \
             losos-focus system pause <unit>... | hold <user> | resume"
        ),
    }
}

fn start(units: &[&str]) -> miette::Result<()> {
    // The person's half first: it needs nobody's permission, so even when
    // the system's half is refused the indexer and backups wait.
    if let Err(e) = pause(&["--user"], USER_SLICE, units, &user_record()?) {
        warn!("{e:?}");
    }
    // --no-block: GameMode waits for this script, and the program that
    // asked for focus waits for GameMode.
    systemctl(&["--no-block", "start", &unit()?])?;
    info!("focus is on");
    Ok(())
}

fn stop() -> miette::Result<()> {
    if let Err(e) = resume(&["--user"], USER_SLICE, &user_record()?) {
        warn!("{e:?}");
    }
    systemctl(&["--no-block", "stop", &unit()?])?;
    info!("focus is off");
    Ok(())
}

fn status() -> miette::Result<()> {
    let user = state(&["--user"], USER_SLICE, "FreezerState");
    let system = state(&[], &unit()?, "ActiveState");
    println!("{USER_SLICE}: {user}");
    println!("{}: {system}", unit()?);
    Ok(())
}

/// Where `start` records the person's units it stopped: their runtime
/// directory, which goes when they log out, as their units do.
fn user_record() -> miette::Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| miette!("XDG_RUNTIME_DIR is not set: not in a session"))?;
    Ok(PathBuf::from(runtime).join("losos-focus/stopped"))
}

/// The person's losos-focus@ unit, which polkit lets only them start.
fn unit() -> miette::Result<String> {
    let user = std::env::var("USER")
        .ok()
        .or_else(|| {
            let out = Command::new("id").arg("-un").output().ok()?;
            Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        })
        .ok_or_else(|| miette!("cannot tell who is running this"))?;
    losos_focus::instance(&user).ok_or_else(|| miette!("{user:?} is not an account name"))
}
