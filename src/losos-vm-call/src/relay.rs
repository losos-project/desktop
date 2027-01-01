//! The host's relay: a socket for each call, open to those it allows.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use miette::{miette, IntoDiagnostic, Result, WrapErr};
use tracing::{debug, info, warn};

use losos_vm_call::{allowed, parse_calls, write_frame, Call, EXIT, SOCKET_DIR, STDERR};

use crate::peer::{group_names, peer_credentials};
use crate::privileged::connect_privileged;

/// Where logind keeps a record of each signed-in user, by uid.
const LOGIND_USERS: &str = "/run/systemd/users";

/// Lets each call in `config` through from its socket to its machine.
pub(super) fn relay(config: &Path) -> Result<()> {
    let text = std::fs::read_to_string(config)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {}", config.display()))?;
    let calls = parse_calls(&text).map_err(|e| miette!("{}: {e}", config.display()))?;
    std::fs::create_dir_all(SOCKET_DIR).into_diagnostic()?;
    let listeners = calls
        .into_iter()
        .map(|call| {
            let path = PathBuf::from(SOCKET_DIR).join(format!("{}.sock", call.name));
            let _ = std::fs::remove_file(&path);
            let listener = UnixListener::bind(&path)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot listen on {}", path.display()))?;
            // Anyone may connect; who gets through is decided per caller.
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666))
                .into_diagnostic()?;
            info!(
                name = call.name,
                cid = call.cid,
                port = call.port,
                "relaying"
            );
            Ok((call, listener))
        })
        .collect::<Result<Vec<_>>>()?;
    std::thread::scope(|scope| {
        for (call, listener) in &listeners {
            scope.spawn(move || {
                std::thread::scope(|connections| {
                    for stream in listener.incoming() {
                        match stream {
                            Ok(stream) => {
                                connections.spawn(move || {
                                    if let Err(e) = relay_one(call, stream) {
                                        warn!(name = call.name, "{e:?}");
                                    }
                                });
                            }
                            Err(e) => warn!(error = %e, "cannot accept"),
                        }
                    }
                });
            });
        }
    });
    Ok(())
}

/// One call through the relay: who is asking, then the bytes both ways.
fn relay_one(call: &Call, mut caller: UnixStream) -> Result<()> {
    let (uid, gid) = peer_credentials(&caller)?;
    let groups = group_names(uid, gid);
    if !allowed(call, uid, &groups, Path::new(LOGIND_USERS)) {
        info!(name = call.name, uid, "refused");
        let _ = write_frame(
            &mut caller,
            STDERR,
            format!(
                "{}: only an administrator, or someone signed in at this computer, may do this\n",
                call.name
            )
            .as_bytes(),
        );
        let _ = write_frame(&mut caller, EXIT, &1i32.to_be_bytes());
        return Ok(());
    }
    debug!(name = call.name, uid, "relaying a call");
    let machine = match connect_privileged(call.cid, call.port) {
        Ok(machine) => machine,
        Err(e) => {
            let _ = write_frame(
                &mut caller,
                STDERR,
                format!(
                    "{}: the machine that does this is not running ({e})\n",
                    call.name
                )
                .as_bytes(),
            );
            let _ = write_frame(&mut caller, EXIT, &1i32.to_be_bytes());
            return Ok(());
        }
    };
    let (mut from_machine, mut to_machine) = (
        machine.try_clone().into_diagnostic()?,
        machine.try_clone().into_diagnostic()?,
    );
    let (mut from_caller, mut to_caller) = (caller.try_clone().into_diagnostic()?, caller);
    // Either side hanging up ends both, so a caller that goes away stops
    // the command in the machine.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = io::copy(&mut from_caller, &mut to_machine);
            let _ = to_machine.shutdown(std::net::Shutdown::Both);
        });
        let _ = io::copy(&mut from_machine, &mut to_caller);
        let _ = to_caller.shutdown(std::net::Shutdown::Both);
        let _ = from_machine.shutdown(std::net::Shutdown::Both);
    });
    Ok(())
}
