//! Runs derisk's Agent in a machine of each person's own (docs/agent.md,
//! "Its own machine").
//!
//!     losos-agent-machine open [LINK]   open the Agent, starting the machine
//!                                       when it is off (the desktop entry)
//!     losos-agent-machine serve-open    start a person's machine and hand it
//!                                       the link (root, one connection)
//!     losos-agent-machine deliver       hand a machine's request to the
//!                                       session of whose machine it is (root,
//!                                       one connection)
//!     losos-agent-machine tools         the person's end of the tools channel
//!                                       (their session)
//!
//! and in the machine:
//!
//!     losos-agent-machine launch        open the Agent's window (one
//!                                       connection from the host's root)
//!     losos-agent-machine relay         derisk's agent socket, carried to the
//!                                       host's tools channel
//!     losos-agent-machine open-uri URI  open a web link on the desktop (the
//!                                       machine's xdg-open)
//!
//! nixos/modules/agent.nix and agent-tools.nix wire the host's half, nixos/guest/agent.nix the
//! machine's.

mod delivery;
mod machine;
mod open;
mod socket;
mod tools;

use std::io::{self, BufRead, BufReader, IsTerminal, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::Value;
use tracing_subscriber::EnvFilter;

use losos_agent_machine::MAX_LINE;
use machine::{launch, open_uri, relay};
use open::{open, serve_open};

fn main() -> ExitCode {
    // stderr, which is the journal for a service.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .without_time()
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("open"), link) if args.len() <= 2 => open(link.map_or("", String::as_str)),
        (Some("serve-open"), None) => serve_open(),
        (Some("deliver"), None) => delivery::Delivery::from_stdin().and_then(|d| d.start()),
        (Some("carry"), None) => delivery::Delivery::from_stdin().and_then(delivery::Delivery::carry),
        (Some("tools"), None) => tools::Session::from_environment().and_then(|s| s.serve()),
        (Some("launch"), None) => launch(),
        (Some("relay"), None) => relay(),
        (Some("open-uri"), Some(uri)) if args.len() == 2 => open_uri(uri),
        _ => Err(miette!(
            "usage: losos-agent-machine open [LINK] | serve-open | deliver | tools | launch | relay | open-uri URI"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}

/// Reads one line of at most [`MAX_LINE`] bytes, without its newline.
fn read_line(reader: &mut impl Read) -> Result<String> {
    let mut line = Vec::new();
    BufReader::new(reader.take(MAX_LINE + 1))
        .read_until(b'\n', &mut line)
        .into_diagnostic()?;
    if line.last() == Some(&b'\n') {
        line.pop();
    } else if line.len() as u64 > MAX_LINE {
        bail!("line too long");
    }
    String::from_utf8(line).into_diagnostic()
}

/// The answer in a reply line: its result, or its error as the error.
fn answer(line: &str) -> Result<Value> {
    let reply: Value = serde_json::from_str(line)
        .into_diagnostic()
        .wrap_err("bad answer")?;
    if reply["ok"] == true {
        Ok(reply["result"].clone())
    } else {
        Err(miette!(
            "{}",
            reply["error"]
                .as_str()
                .unwrap_or("refused without a reason")
        ))
    }
}

/// `$XDG_RUNTIME_DIR`, the session's.
fn runtime_dir() -> Result<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| miette!("XDG_RUNTIME_DIR is not set"))
}

/// A socket at `path`, in a folder of the person's, for them alone. One
/// left there from before is taken away first.
fn listen(path: &Path) -> Result<UnixListener> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e).into_diagnostic(),
        _ => {}
    }
    let listener = UnixListener::bind(path).into_diagnostic()?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).into_diagnostic()?;
    Ok(listener)
}
