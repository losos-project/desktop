//! `losos-vpn`, on the host and in sys-vpn (docs/vpn.md).
//!
//! On the host:
//!
//!   losos-vpn providers         the providers it takes, with their owners
//!   losos-vpn status            the provider set, and whether sys-vpn runs
//!   losos-vpn set <provider>    the provider's WireGuard file on stdin
//!   losos-vpn off               back to the network's own way out
//!
//! `set` and `off` run as root through losos-admin-call, which has polkit
//! ask an administrator first (docs/privileges.md).
//!
//! In sys-vpn, `losos-vpn up <file>` makes the tunnel and keeps it up.

use std::path::Path;
use std::process::{ExitCode, Stdio};

use miette::miette;

use losos_vpn::Provider;

mod host;
mod tunnel;

use host::{as_root, check, off, providers, set, status};
use tunnel::up;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .without_time()
        .with_writer(std::io::stderr)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["providers"] => {
            providers();
            Ok(())
        }
        [] | ["status"] => status(),
        ["set", provider] => Provider::ask_for_file(provider)
            .map_err(|e| miette!(e))
            .and_then(|()| as_root(&args, Stdio::inherit()))
            .and_then(|()| set(provider)),
        ["off"] => as_root(&args, Stdio::null()).and_then(|()| off()),
        ["check", provider] => check(provider),
        ["up", file] => up(Path::new(file)),
        _ => Err(miette!(
            "usage: losos-vpn [providers|status|set <provider>|off|check <provider>|up <file>]"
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
