//! Says how far Tor has got with connecting, as `name=value` lines. Runs in
//! the Tor gateway for `losos-schizo status` on the host (docs/schizo-mode.md).

use std::{os::unix::net::UnixStream, time::Duration};

use miette::{IntoDiagnostic, Result, WrapErr, miette};

use losos_tor_status::Bootstrap;

fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| miette!("usage: losos-tor-status CONTROL_SOCKET"))?;
    let control = UnixStream::connect(path)
        .into_diagnostic()
        .wrap_err("Tor does not run yet")?;
    control
        .set_read_timeout(Some(Duration::from_secs(5)))
        .into_diagnostic()?;
    let answer = Bootstrap::ask(control)
        .into_diagnostic()
        .wrap_err("Tor did not answer")?;
    let bootstrap =
        Bootstrap::read(&answer).ok_or_else(|| miette!("Tor did not say how far it is"))?;
    print!("{bootstrap}");
    Ok(())
}
