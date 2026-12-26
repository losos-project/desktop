//! `losos-portal serve`, in the portal machine as the person: each request
//! the relay passes on is put to the backend that answers it on this
//! machine's session bus, GTK's or derisk's, whose dialog then shows on
//! the desktop through the machine's waypipe.
//!
//! Only the relay can ask: a request must come from the host, from a port
//! only root there can bind.

mod backends;
mod withdrawal;

use std::sync::Arc;
use std::thread;

use miette::{Context, IntoDiagnostic, Result};
use tracing::{debug, info, warn};
use vsock::{VsockListener, VMADDR_CID_ANY};

use self::backends::Backends;
use crate::{HOST_CID, PRIVILEGED_PORTS, SERVE_PORT};

/// Serves the relay for as long as the program runs.
///
/// # Errors
/// If the session bus, the frontend's name or the vsock port cannot be had.
pub fn run() -> Result<()> {
    let bus = zbus::blocking::Connection::session()
        .into_diagnostic()
        .wrap_err("connecting to the session bus")?;
    let backends = Arc::new(
        Backends::on(bus)
            .into_diagnostic()
            .wrap_err("taking the frontend's name")?,
    );
    let listener = VsockListener::bind_with_cid_port(VMADDR_CID_ANY, SERVE_PORT)
        .into_diagnostic()
        .wrap_err_with(|| format!("listening on vsock port {SERVE_PORT}"))?;
    info!(port = SERVE_PORT, "serving the portals");
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                warn!(error = %e, "accept");
                continue;
            }
        };
        match stream.peer_addr() {
            Ok(peer) if peer.cid() == HOST_CID && PRIVILEGED_PORTS.contains(&peer.port()) => {}
            Ok(peer) => {
                warn!(
                    cid = peer.cid(),
                    port = peer.port(),
                    "refused: not the host's relay"
                );
                continue;
            }
            Err(e) => {
                warn!(error = %e, "refused: no peer address");
                continue;
            }
        }
        let backends = Arc::clone(&backends);
        thread::spawn(move || {
            if let Err(e) = backends.answer(stream) {
                debug!(error = %e, "request");
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
