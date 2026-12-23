//! `losos-flatpak-guest <port>`: the half in the Flatpak machine, which the
//! host's `flatpak` puts there and starts through the guest agent, as root.
//! The token is on its standard input.

use std::io;

use losos_flatpak::{Runner, Token, UserUnit};
use miette::{IntoDiagnostic, WrapErr, miette};
use vsock::{VMADDR_CID_HOST, VsockStream};

fn main() -> miette::Result<()> {
    // The machine powers itself off after ten minutes without a process of
    // this name (nixos/guest/flatpak.nix), however long an install takes.
    std::fs::write("/proc/self/comm", "flatpak").into_diagnostic()?;
    let port = std::env::args()
        .nth(1)
        .and_then(|port| port.parse().ok())
        .ok_or_else(|| miette!("usage: losos-flatpak-guest <port>"))?;
    let mut token = String::new();
    io::stdin().read_line(&mut token).into_diagnostic()?;
    let token = Token::parse(&token).ok_or_else(|| miette!("no token"))?;
    let link = VsockStream::connect_with_cid_port(VMADDR_CID_HOST, port)
        .into_diagnostic()
        .wrap_err("cannot reach the host")?;
    let runner = Runner::new(link, &token).into_diagnostic()?;
    UserUnit::settle();
    runner.run(token, &UserUnit).into_diagnostic()
}
