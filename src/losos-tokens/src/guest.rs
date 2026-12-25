//! A machine: makes the host's keys and readers its own, and lets the host
//! reach the localhost ports it serves.

mod keys;
mod localhost;

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::Duration;

use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{debug, info, warn};
use vsock::{VsockAddr, VsockStream};

use losos_tokens::SMART_CARDS_PORT;

use crate::options::GuestOptions;
use crate::splice::splice;
use keys::keys_from_host;
use localhost::localhost_for_host;

/// How long a machine waits before it tries the host again.
const RETRY_AFTER: Duration = Duration::from_secs(2);

pub(super) fn guest(options: &GuestOptions) -> Result<()> {
    std::thread::scope(|scope| {
        scope.spawn(|| loop {
            if options.cards_only {
                return;
            }
            if let Err(e) = keys_from_host(options) {
                debug!("{e:?}");
            }
            std::thread::sleep(RETRY_AFTER);
        });
        if !options.serve.is_empty() {
            scope.spawn(|| {
                if let Err(e) = localhost_for_host(options) {
                    warn!("{e:?}");
                }
            });
        }
        cards_from_host(&options.pcsc_socket, options.host_cid)
    })
}

/// Listens where programs look for pcscd and passes each connection to the
/// host's.
fn cards_from_host(socket: &Path, host_cid: u32) -> Result<()> {
    if let Some(dir) = socket.parent() {
        std::fs::create_dir_all(dir).into_diagnostic()?;
    }
    let _ = std::fs::remove_file(socket);
    let listener = UnixListener::bind(socket)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot listen on {}", socket.display()))?;
    // Every program may ask, as with pcscd's own socket; what a card does
    // is up to its PIN.
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o666)).into_diagnostic()?;
    info!(socket = %socket.display(), "passing smart card connections to the host");
    std::thread::scope(|scope| {
        for client in listener.incoming() {
            let Ok(client) = client else { continue };
            scope.spawn(move || {
                match VsockStream::connect(&VsockAddr::new(host_cid, SMART_CARDS_PORT)) {
                    Ok(host) => {
                        let _ = splice(&client, &host);
                    }
                    Err(e) => warn!(error = %e, "cannot reach the host's smart card readers"),
                }
            });
        }
    });
    Ok(())
}
