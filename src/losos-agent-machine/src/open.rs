//! Opening the Agent, on the host: the person's end, and root's, which starts
//! their machine and hands it the link.

use std::io::{self, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::time::{Duration, Instant};

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use serde_json::Value;
use tracing::{debug, info, warn};

use losos_agent_machine::{agent_link, reply, Person, Port, OPEN_SOCKET};

use crate::socket::{connect_reserved, peer_uid};
use crate::{answer, read_line};

/// How long `serve-open` waits for a machine it started to listen. It boots
/// in seconds with KVM; under emulation, with no KVM, it takes minutes.
const BOOT_WAIT: Duration = Duration::from_mins(10);

/// What the desktop entry runs: asks the host's root end to open the Agent
/// in this person's machine, with `link` when there is one.
pub(super) fn open(link: &str) -> Result<()> {
    if agent_link(link).is_none() {
        bail!("{link} is not a link the Agent opens");
    }
    let mut stream = UnixStream::connect(OPEN_SOCKET)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot reach the Agent's machine at {OPEN_SOCKET}"))?;
    writeln!(stream, "{link}").into_diagnostic()?;
    answer(&read_line(&mut stream)?).map(drop)
}

/// One connection to [`OPEN_SOCKET`], on stdin: the person at its other end
/// is who the kernel says connected, never anyone the request names. Starts
/// their machine when it is off, waits for it to listen, and hands it the
/// link. The machine's unit binds itself to the person's own systemd, so it
/// only starts while they are signed in, and stops when they sign out.
pub(super) fn serve_open() -> Result<()> {
    // systemd hands the accepted connection over as stdin. This is a copy of
    // it, so the person sees it close when this program ends, just after.
    let stdin = io::stdin().as_fd().try_clone_to_owned();
    let mut person = UnixStream::from(stdin.into_diagnostic()?);
    let result = (|| -> Result<()> {
        let uid = peer_uid(&person).into_diagnostic()?;
        let whose = Person::new(uid).ok_or_else(|| miette!("uid {uid} has no Agent machine"))?;
        let cid = whose.cid();
        let request = read_line(&mut person)?;
        let link = agent_link(&request).ok_or_else(|| miette!("not a link the Agent opens"))?;
        let status = Command::new("systemctl")
            .args(["start", &whose.unit()])
            .status()
            .into_diagnostic()?;
        if !status.success() {
            bail!("could not start {}", whose.unit());
        }
        let deadline = Instant::now() + BOOT_WAIT;
        let mut machine = loop {
            match connect_reserved(cid, Port::Launch as u32) {
                Ok(machine) => break machine,
                Err(error) if Instant::now() < deadline => {
                    debug!(%error, cid, "not listening yet");
                    std::thread::sleep(Duration::from_secs(1));
                }
                Err(error) => {
                    return Err(error)
                        .into_diagnostic()
                        .wrap_err("the Agent's machine did not start in time");
                }
            }
        };
        info!(uid, cid, link, "opening the Agent");
        writeln!(machine, "{link}").into_diagnostic()?;
        answer(&read_line(&mut machine)?).map(drop)
    })();
    if let Err(report) = &result {
        warn!("{report:?}");
    }
    let line = reply(
        result
            .as_ref()
            .map(|()| Value::Null)
            .map_err(ToString::to_string),
    );
    writeln!(person, "{line}").into_diagnostic()
}
