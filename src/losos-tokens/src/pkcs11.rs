//! Signing in with the eID card: both ends of the PKCS#11 connection between
//! the host and the eID machine.

use std::io;
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::Command;

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use nix::sys::socket::{getpeername, getsockopt, sockopt::PeerCredentials};
use tracing::{debug, info, warn};
use vsock::{VsockAddr, VsockStream, VMADDR_CID_ANY, VMADDR_CID_HOST};

use losos_tokens::{active_uid, PKCS11_PORT, PRIVILEGED_PORTS};
use losos_vm_call::next_ports;

use crate::options::cid;
use crate::splice::splice;

/// The host's end: a PKCS#11 client's connection, which systemd accepted
/// on /run/losos-eid/pkcs11.sock and passes as stdin, goes on to the eID
/// machine at `--machine-cid` if root or the person at the seat made it.
pub(super) fn pkcs11_relay(args: &[String]) -> Result<()> {
    let machine = match args {
        [flag, value] if flag == "--machine-cid" => cid(flag, value)?,
        _ => {
            bail!("usage: losos-tokens pkcs11-relay --machine-cid CID");
        }
    };
    // StandardInput=socket makes stdin the accepted connection. Stdin stays
    // open beside this copy, so the client sees the end when `splice` shuts
    // the connection down, or when this program ends.
    let client = io::stdin().as_fd().try_clone_to_owned().into_diagnostic()?;
    let client = UnixStream::from(client);
    let uid = getsockopt(&client, PeerCredentials)
        .into_diagnostic()
        .wrap_err("cannot tell who connected")?
        .uid();
    // homed and homectl run as root to read the card at login and when a
    // person enrols it. Anyone else is let in only while at the seat, as
    // pcscd lets them at the readers; a card's certificate names its
    // holder, so nobody signed in elsewhere reads it.
    let seat = std::fs::read_to_string("/run/systemd/seats/seat0").unwrap_or_default();
    if uid != 0 && active_uid(&seat) != Some(uid) {
        info!(uid, "refused the eID card: not root and not at the seat");
        return Ok(());
    }
    let stream = connect_privileged(machine, PKCS11_PORT)?;
    debug!(uid, "passing a PKCS#11 client to the eID machine");
    splice(&client, &stream)
}

/// A vsock connection to `cid`'s `port` from a privileged local port,
/// which tells the other end only a privileged program made it.
fn connect_privileged(cid: u32, port: u32) -> Result<VsockStream> {
    use nix::errno::Errno;
    use nix::sys::socket::{bind, connect, socket, AddressFamily, SockFlag, SockType};

    // Another port than the client before this one had.
    for local in next_ports() {
        let fd: OwnedFd = socket(
            AddressFamily::Vsock,
            SockType::Stream,
            SockFlag::SOCK_CLOEXEC,
            None,
        )
        .into_diagnostic()?;
        match bind(fd.as_raw_fd(), &VsockAddr::new(VMADDR_CID_ANY, local)) {
            Ok(()) => {}
            Err(Errno::EADDRINUSE) => continue,
            Err(e) => {
                return Err(e)
                    .into_diagnostic()
                    .wrap_err("cannot bind a privileged vsock port (CAP_NET_BIND_SERVICE)");
            }
        }
        connect(fd.as_raw_fd(), &VsockAddr::new(cid, port))
            .into_diagnostic()
            .wrap_err("cannot reach the eID machine")?;
        return Ok(VsockStream::from(fd));
    }
    bail!("every privileged vsock port is in use");
}

/// The eID machine's end: runs the rest of the command line, `p11-kit
/// remote` and the module, on the connection systemd accepted on
/// `PKCS11_PORT` and passes as stdin and stdout, if the host's relay made it.
pub(super) fn pkcs11_serve(args: &[String]) -> Result<()> {
    let mut host_cid = VMADDR_CID_HOST;
    let mut args = args.iter();
    let program: Vec<&String> = loop {
        match args.next().map(String::as_str) {
            Some("--host-cid") => {
                let value = args
                    .next()
                    .ok_or_else(|| miette!("--host-cid needs a value"))?;
                host_cid = cid("--host-cid", value)?;
            }
            Some("--") => break args.collect(),
            _ => {
                bail!("usage: losos-tokens pkcs11-serve [--host-cid CID] -- PROGRAM [ARG]...");
            }
        }
    };
    let Some((program, program_args)) = program.split_first() else {
        bail!("pkcs11-serve needs a program to run");
    };
    // StandardInput=socket makes stdin the accepted connection. The program
    // gets it as it is, so it is only asked who is at the other end.
    let peer: VsockAddr = getpeername(io::stdin().as_raw_fd()).into_diagnostic()?;
    // The machine's own programs, and every other machine, have other
    // addresses; on the host, only the relay can bind a privileged port.
    if peer.cid() != host_cid || peer.port() >= PRIVILEGED_PORTS {
        warn!(
            cid = peer.cid(),
            port = peer.port(),
            "refused a PKCS#11 client that is not the host's relay"
        );
        return Ok(());
    }
    info!("serving the eID card's PKCS#11 module to the host");
    Err(Command::new(program).args(program_args).exec())
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot run {program}"))
}
