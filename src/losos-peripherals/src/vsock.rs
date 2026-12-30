//! vsock streams, which std has no type for, as Files: a connected socket
//! reads and writes like one, and USB/IP's kernel halves take it by its
//! descriptor.
//!
//! Only the host connects. A machine listens, and can be reached by the
//! host alone, since vsock carries nothing from one machine to another.
//! On the host anyone may connect to a machine, though, so the host binds
//! its end to a port below 1024, which only root can, and the machine's
//! listener drops a connection from any other: a person signed in to the
//! host cannot ask the USB machine for someone's device.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};

use losos_vm_call::next_ports;
use nix::sys::socket::{self, AddressFamily, Backlog, SockFlag, SockType};
use vsock::{VsockAddr, VsockListener, VMADDR_CID_ANY};

/// The host's address, as a machine sees it.
pub const HOST: u32 = 2;
/// Ports below this only root can bind.
const PRIVILEGED: u32 = 1024;

fn socket() -> io::Result<OwnedFd> {
    let (family, stream) = (AddressFamily::Vsock, SockType::Stream);
    Ok(socket::socket(
        family,
        stream,
        SockFlag::SOCK_CLOEXEC,
        None,
    )?)
}

fn bind(fd: &OwnedFd, port: u32) -> io::Result<()> {
    let address = VsockAddr::new(VMADDR_CID_ANY, port);
    Ok(socket::bind(fd.as_raw_fd(), &address)?)
}

/// Connects to `port` of machine `cid` from a privileged port of the
/// host's: another one each time, as `next_ports` says.
///
/// # Errors
/// When none is free, or the machine does not listen on `port`.
pub fn connect(cid: u32, port: u32) -> io::Result<File> {
    let fd = socket()?;
    let mut bound = false;
    for local in next_ports() {
        match bind(&fd, local) {
            Ok(()) => {
                bound = true;
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => {}
            Err(e) => return Err(e),
        }
    }
    if !bound {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "no privileged vsock port is free",
        ));
    }
    socket::connect(fd.as_raw_fd(), &VsockAddr::new(cid, port))?;
    Ok(File::from(fd))
}

/// A machine's listener, which takes connections from the host's root
/// alone.
pub struct Listener(VsockListener);

impl Listener {
    /// Listens on `port`.
    ///
    /// # Errors
    /// When the kernel does not give it.
    pub fn bind(port: u32) -> io::Result<Listener> {
        let fd = socket()?;
        bind(&fd, port)?;
        socket::listen(&fd, Backlog::new(8)?)?;
        Ok(Listener(VsockListener::from(fd)))
    }

    /// The next connection from the host's root; any other is closed.
    ///
    /// # Errors
    /// When the kernel has none to give.
    pub fn accept(&self) -> io::Result<File> {
        loop {
            let (conn, peer) = match self.0.accept() {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                accepted => accepted?,
            };
            if peer.cid() == HOST && peer.port() < PRIVILEGED {
                return Ok(File::from(OwnedFd::from(conn)));
            }
            tracing::warn!(
                cid = peer.cid(),
                port = peer.port(),
                "refused a connection not from the host's root"
            );
        }
    }
}
