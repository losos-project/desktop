//! losos-backup: each person's backups to a LosOS box (docs/backup.md).
//!
//! Its commands, which derisk Settings' Backups page runs:
//!
//!     losos-backup status                 # JSON: settings, the last run, the boxes
//!     losos-backup choose BOX             # pin BOX's certificate, print its fingerprint
//!     losos-backup sign-in box            # both, through LosOS Login; prints the link and code
//!     losos-backup sign-in cloud NAME     # the password on stdin
//!     losos-backup sign-in git            # a LosOS Git token on stdin
//!     losos-backup sign-out cloud|git
//!     losos-backup on|off
//!     losos-backup every HOURS            # how long between backups, 1 to 168
//!     losos-backup run [--if-due]         # back up now, or when one is due
//!
//! `run --if-due` is what the user timer starts every hour.

use std::{
    io::{self, IsTerminal},
    process::ExitCode,
};

use losos_backup::{
    config::{Paths, MAX_HOURS},
    run::{self, Outcome},
    Error,
};
use miette::{miette, IntoDiagnostic, MietteDiagnostic, Result};
use tracing_subscriber::EnvFilter;

mod commands;

use commands::{choose, sign_in, sign_in_box, sign_out};

const USAGE: &str = "usage: losos-backup status | choose BOX | sign-in box | sign-in cloud NAME | sign-in git | sign-out cloud|git | on | off | every HOURS | run [--if-due]";

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .init();
    match main_inner() {
        Ok(code) => code,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}

/// A box error as a diagnostic.
fn report(e: Error) -> miette::Report {
    MietteDiagnostic::new(e.message).into()
}

fn main_inner() -> Result<ExitCode> {
    let paths = Paths::from_env().ok_or_else(|| miette!("HOME is not set"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["status"] => {
            println!(
                "{}",
                serde_json::to_string(&run::status(&paths)).into_diagnostic()?
            );
        }
        ["choose", name] => choose(&paths, name)?,
        ["sign-in", "box"] => sign_in_box(&paths)?,
        ["sign-in", "cloud", login] => sign_in(&paths, "cloud", login)?,
        ["sign-in", "git"] => sign_in(&paths, "git", "")?,
        ["sign-out", which @ ("cloud" | "git")] => sign_out(&paths, which)?,
        [on @ ("on" | "off")] => {
            let mut config = paths.load_config().into_diagnostic()?;
            config.enabled = *on == "on";
            paths.save_config(&config).into_diagnostic()?;
        }
        ["every", hours] => {
            let hours = hours
                .parse::<u32>()
                .ok()
                .filter(|h| (1..=MAX_HOURS).contains(h))
                .ok_or_else(|| miette!("HOURS is a whole number from 1 to {MAX_HOURS}"))?;
            let mut config = paths.load_config().into_diagnostic()?;
            config.every_hours = hours;
            paths.save_config(&config).into_diagnostic()?;
        }
        ["run", rest @ ..] if rest.iter().all(|a| *a == "--if-due") => {
            match run::run(&paths, !rest.is_empty()).map_err(report)? {
                Some(r) if r.outcome == Outcome::Failed => return Ok(ExitCode::FAILURE),
                _ => {}
            }
        }
        _ => {
            eprintln!("{USAGE}");
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}
