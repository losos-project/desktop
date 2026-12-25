//! The machine's localhost ports: telling the host which are served, and
//! taking the connections it passes on.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

use crossbeam_channel::Receiver;
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};
use vsock::{VsockAddr, VsockListener, VsockStream, VMADDR_CID_ANY};

use losos_tokens::{listening, Frame, LOCALHOST_PORT};

use crate::options::GuestOptions;
use crate::splice::splice;

/// How often a machine looks at what listens on the ports it serves. An
/// app takes longer than that to start and be clicked through.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// Tells the host whenever something starts or stops listening on one of
/// the served ports, until `stop` disconnects.
pub(super) fn announce(options: &GuestOptions, to_host: &Mutex<VsockStream>, stop: &Receiver<()>) {
    let mut served = BTreeSet::new();
    loop {
        let tables = ["/proc/net/tcp", "/proc/net/tcp6"]
            .map(|t| std::fs::read_to_string(t).unwrap_or_default());
        for &port in &options.serve {
            let now = tables.iter().any(|t| listening(t, options.localhost, port));
            let frame = match (now, served.contains(&port)) {
                (true, false) => Frame::Serves { port },
                (false, true) => Frame::Stopped { port },
                _ => continue,
            };
            if to_host.lock().unwrap().write_all(&frame.encode()).is_err() {
                return;
            }
            if now {
                info!(port, "serving a localhost port to the host");
                served.insert(port);
            } else {
                info!(port, "no longer serving a localhost port");
                served.remove(&port);
            }
        }
        if stop.recv_timeout(LOOK_EVERY) != Err(crossbeam_channel::RecvTimeoutError::Timeout) {
            return;
        }
    }
}

/// Takes the host's connections for this machine's localhost: each names
/// its port first, and only a port this machine serves is reached.
pub(super) fn localhost_for_host(options: &GuestOptions) -> Result<()> {
    let listener = VsockListener::bind(&VsockAddr::new(VMADDR_CID_ANY, LOCALHOST_PORT))
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot listen on vsock port {LOCALHOST_PORT}"))?;
    std::thread::scope(|scope| {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            // Only the host forwards: no other address may reach in.
            if stream.peer_addr().map(|a| a.cid()).ok() != Some(options.host_cid) {
                continue;
            }
            scope.spawn(move || {
                let mut port = [0u8; 2];
                if stream.read_exact(&mut port).is_err() {
                    return;
                }
                let port = u16::from_le_bytes(port);
                if !options.serve.contains(&port) {
                    warn!(
                        port,
                        "the host asked for a port this machine does not serve"
                    );
                    return;
                }
                match TcpStream::connect((options.localhost, port)) {
                    Ok(local) => {
                        let _ = splice(&stream, &local);
                    }
                    Err(e) => warn!(port, error = %e, "nothing answers on the served port"),
                }
            });
        }
    });
    Ok(())
}
