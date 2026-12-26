//! What runs in the machine: opening the Agent's window, carrying derisk's agent
//! socket to the desktop, and opening web links there.

use std::io::{self, Write};
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::process::Command;

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::{json, Value};
use tracing::{info, warn};
use vsock::{VsockAddr, VsockStream, VMADDR_CID_HOST};

use losos_agent_machine::{agent_link, reply, Port};

use crate::{answer, listen, read_line, runtime_dir};

/// The host's end of the tools channel, from the machine.
fn connect_tools() -> Result<VsockStream> {
    VsockStream::connect(&VsockAddr::new(VMADDR_CID_HOST, Port::Tools as u32))
        .into_diagnostic()
        .wrap_err("cannot reach the desktop's tools channel")
}

/// One request on the tools channel, from the machine.
fn call_host(request: &Value) -> Result<Value> {
    let mut host = connect_tools()?;
    writeln!(host, "{request}").into_diagnostic()?;
    answer(&read_line(&mut host)?)
}

/// One connection on [`Port::Launch`], on stdin: from the host's root, or
/// refused. Draws in the desktop's theme, then opens the Agent's window
/// with the link, or hands the link to the window already open. The window
/// runs in a unit of its own, not this connection's, which ends here.
pub(super) fn launch() -> Result<()> {
    // systemd hands the accepted connection over as stdin. This is a copy of
    // it, so the host sees it close when this program ends, just after.
    let stdin = io::stdin().as_fd().try_clone_to_owned();
    let mut host = VsockStream::from(stdin.into_diagnostic()?);
    let peer = host.peer_addr().into_diagnostic()?;
    if peer.cid() != VMADDR_CID_HOST || peer.port() >= 1024 {
        warn!(
            cid = peer.cid(),
            port = peer.port(),
            "refused: not the host's root"
        );
        return Ok(());
    }
    let result = (|| -> Result<()> {
        let request = read_line(&mut host)?;
        let link = agent_link(&request).ok_or_else(|| miette!("not a link the Agent opens"))?;
        match call_host(&json!({"method": "theme"})) {
            Ok(theme) => {
                let dir = runtime_dir()?.join("derisk");
                std::fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(&dir)
                    .into_diagnostic()?;
                std::fs::write(dir.join("theme.json"), theme.to_string()).into_diagnostic()?;
            }
            Err(error) => info!(%error, "drawing in the Agent's own theme"),
        }
        let mut agent = Command::new("systemd-run");
        agent.args(["--user", "--collect", "--quiet", "--", "derisk-agent"]);
        if !link.is_empty() {
            agent.arg(link);
        }
        let status = agent.status().into_diagnostic()?;
        if !status.success() {
            bail!("could not start the Agent");
        }
        Ok(())
    })();
    let line = reply(
        result
            .as_ref()
            .map(|()| Value::Null)
            .map_err(ToString::to_string),
    );
    writeln!(host, "{line}").into_diagnostic()?;
    result
}

/// derisk's agent socket in the machine, `$XDG_RUNTIME_DIR/derisk/agent.sock`,
/// where `derisk mcp` and the Agent look for it: each connection is carried
/// to the host's tools channel, which decides what reaches the desktop.
pub(super) fn relay() -> Result<()> {
    let dir = runtime_dir()?.join("derisk");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .into_diagnostic()?;
    let listener = listen(&dir.join("agent.sock"))?;
    info!("carrying derisk's agent socket to the desktop");
    std::thread::scope(|scope| {
        for stream in listener.incoming() {
            match stream {
                Ok(local) => {
                    scope.spawn(move || {
                        if let Err(e) = splice(&local) {
                            warn!("{e:?}");
                        }
                    });
                }
                Err(e) => warn!(error = %e, "cannot accept"),
            }
        }
    });
    Ok(())
}

fn splice(local: &UnixStream) -> Result<()> {
    let host = connect_tools()?;
    let (mut from_local, mut to_local) = (
        local.try_clone().into_diagnostic()?,
        local.try_clone().into_diagnostic()?,
    );
    let (mut from_host, mut to_host) = (host.try_clone().into_diagnostic()?, host);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = io::copy(&mut from_local, &mut to_host);
            let _ = to_host.shutdown(Shutdown::Write);
        });
        let _ = io::copy(&mut from_host, &mut to_local);
        let _ = local.shutdown(Shutdown::Both);
    });
    Ok(())
}

/// The machine's xdg-open: a web link opens in the person's browser on the
/// desktop. Nothing else does; a file here is the person's, in their Agent
/// folder, for them to open on the desktop.
pub(super) fn open_uri(uri: &str) -> Result<()> {
    if !losos_agent_machine::is_web_url(uri) {
        bail!("the Agent's machine opens web links only, on the desktop: {uri}");
    }
    call_host(&json!({"method": "open_uri", "uri": uri})).map(drop)
}
