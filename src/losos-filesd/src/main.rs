//! The files machine's one program (docs/files-machine.md).
//!
//!     losos-filesd init [<config>]     PID 1: starts the daemon, reaps
//!     losos-filesd daemon [<config>]   mounts what is plugged in, powers
//!                                      off when nothing has been for a while
//!     losos-filesd list                the volumes: name, type, size, device
//!     losos-filesd sftp <name>         serves a volume over SFTP on stdio
//!     losos-filesd eject <name>        unmounts it and lets the device go
//!     losos-filesd add <name> <url>    keeps a network share, its user and
//!                                      password on stdin, one per line
//!     losos-filesd remove <name>       forgets a network share

mod daemon;
mod devices;
mod host_calls;
mod init;
mod network_shares;
mod programs;
mod setup;

use std::io::{self, IsTerminal};
use std::process::{Command, ExitCode, Stdio};

use losos_filesd::Config;
use miette::{miette, IntoDiagnostic, Result, WrapErr};
use tracing::{debug, warn};
use tracing_subscriber::EnvFilter;

use daemon::daemon;
use host_calls::{eject, list, sftp};
use init::init;
use network_shares::{add_share, remove_share};

/// Where the configuration is in the initrd.
const CONFIG: &str = "/etc/losos-filesd.conf";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    // The daemon logs to the console, which is the machine's serial port
    // and so its unit's journal on the host; a call's stderr is its caller's.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new(match command {
                Some("init" | "daemon") => "info",
                _ => "warn",
            })
        }))
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .without_time()
        .init();

    let config_path = || args.get(1).map_or(CONFIG, String::as_str);
    let result = match (command, args.len()) {
        (Some("init"), _) => init(config_path()),
        (Some("daemon"), _) => daemon(config_path()),
        (Some("list"), 1) => {
            list();
            Ok(())
        }
        (Some("sftp"), 2) => sftp(&args[1]),
        (Some("eject"), 2) => eject(&args[1]),
        (Some("add"), 3) => add_share(&args[1], &args[2]),
        (Some("remove"), 2) => remove_share(&args[1]),
        _ => Err(miette!(
            "usage: losos-filesd init|daemon [<config>]\n       \
             losos-filesd list\n       \
             losos-filesd sftp|eject|remove <name>\n       \
             losos-filesd add <name> <url>"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:?}");
            ExitCode::FAILURE
        }
    }
}

fn run(program: &str, args: &[&str]) -> bool {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            debug!(program, ?args, stderr = %String::from_utf8_lossy(&out.stderr).trim(), "failed");
            false
        }
        Err(e) => {
            warn!(program, error = %e, "cannot run");
            false
        }
    }
}

fn read_config(path: &str) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {path}"))?;
    Config::parse(&text).map_err(|e| miette!("{path}: {e}"))
}
