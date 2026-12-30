//! One of the host's sockets, inside the machine.

use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;

use miette::{Context, IntoDiagnostic, Result};
use vsock::{VMADDR_CID_HOST, VsockStream};

use crate::owned::Owned;
use crate::port::Port;
use crate::session::Session;

/// A Unix socket in the machine whose every connection goes to the host's
/// socket at `port`.
#[derive(Clone, Copy, Debug)]
pub struct Bridge {
    pub port: Port,
}

impl Bridge {
    /// Listens at `path` and serves it from threads of its own.
    pub fn serve(self, path: &Path) -> Result<()> {
        let listener = UnixListener::bind(path)
            .into_diagnostic()
            .wrap_err_with(|| format!("listening at {}", path.display()))?;
        thread::spawn(move || {
            for app in listener.incoming().flatten() {
                thread::spawn(move || {
                    if let Err(error) = self.connect(&app) {
                        tracing::warn!(port = ?self.port, %error, "a connection to the host failed");
                    }
                });
            }
        });
        Ok(())
    }

    fn connect(self, app: &UnixStream) -> std::io::Result<()> {
        let host = VsockStream::connect_with_cid_port(VMADDR_CID_HOST, self.port.number())?;
        let end = || {
            // libkrun closes the host's side on either half, so the app's
            // end is the connection's.
            let _ = host.shutdown(Shutdown::Both);
        };
        if self.port == Port::Bus {
            let dial =
                || VsockStream::connect_with_cid_port(VMADDR_CID_HOST, Port::Secret.number());
            let mut session = Session::with(app, dial);
            session.taken = Owned::from_environment();
            session.run(&host, &host, end);
            return Ok(());
        }
        let (from_host, to_app) = (host.try_clone()?, app.try_clone()?);
        thread::scope(|scope| {
            scope.spawn(|| {
                let _ = Self::copy(&from_host, &to_app);
                let _ = to_app.shutdown(Shutdown::Write);
            });
            let _ = Self::copy(app, &host);
            end();
        });
        Ok(())
    }

    fn copy(mut from: impl Read, mut to: impl Write) -> std::io::Result<()> {
        let mut buffer = vec![0; 64 * 1024];
        loop {
            match from.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(read) => to.write_all(&buffer[..read])?,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
}
