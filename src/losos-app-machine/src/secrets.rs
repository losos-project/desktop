//! The app's secret, which the host's secret portal gives it.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use miette::{Context, IntoDiagnostic, Result, miette};
use zbus::blocking::{MessageIterator, connection::Builder};
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

use crate::answer::{Answer, Portal, Reply};

/// Gives a machine its app's secret whenever it connects. The portal passes
/// a secret through an open file, which cannot leave the host, so the host
/// asks in the app's place. It asks through the app's own `xdg-dbus-proxy`,
/// so the portal takes it for that app and for no other, and it reads
/// nothing from the machine.
#[derive(Debug)]
pub struct Secrets {
    /// The proxy's socket.
    pub bus: PathBuf,
}

impl Secrets {
    /// Longer than any secret. GNOME's keyring has 64 bytes.
    const LONGEST: u64 = 64 * 1024;
    /// How long the portal may take for what does not wait for the person.
    const PATIENCE: Duration = Duration::from_secs(25);

    /// Listens at `path`, and serves one connection after another: an app
    /// that asks again while the person unlocks the keyring waits for them.
    pub fn serve(self, path: &std::path::Path) -> Result<()> {
        let listener = UnixListener::bind(path)
            .into_diagnostic()
            .wrap_err_with(|| format!("listening at {}", path.display()))?;
        thread::spawn(move || {
            for machine in listener.incoming().flatten() {
                if let Err(error) = self.answer(&machine) {
                    tracing::warn!(%error, "the app did not get its secret");
                }
            }
        });
        Ok(())
    }

    fn answer(&self, mut machine: &UnixStream) -> Result<()> {
        let bus = UnixStream::connect(&self.bus).into_diagnostic()?;
        let bus = Builder::async_io_unix_stream(bus)
            .method_timeout(Self::PATIENCE)
            .build()
            .into_diagnostic()?;
        let messages = MessageIterator::from(&bus);
        // A pair of sockets rather than a pipe, for the time limit.
        let (ours, theirs) = UnixStream::pair().into_diagnostic()?;
        ours.set_read_timeout(Some(Self::PATIENCE))
            .into_diagnostic()?;
        let asked = bus
            .call_method(
                Some(Portal::Name.text()),
                Portal::Path.text(),
                Some(Portal::Secret.text()),
                Portal::RetrieveSecret.text(),
                &(Fd::from(&theirs), HashMap::<&str, Value>::new()),
            )
            .into_diagnostic()
            .wrap_err("asking the secret portal")?;
        drop(theirs);
        let header = asked.header();
        let portal = header.sender().ok_or_else(|| miette!("no sender"))?;
        let request: OwnedObjectPath = asked.body().deserialize().into_diagnostic()?;
        writeln!(machine, "{portal}").into_diagnostic()?;

        for message in messages {
            let message = message.into_diagnostic()?;
            let header = message.header();
            if header.sender() != Some(portal)
                || header.path() != Some(&*request)
                || header
                    .member()
                    .is_none_or(|name| name != Portal::Response.text())
            {
                continue;
            }
            let (reply, _): (u32, HashMap<String, OwnedValue>) =
                message.body().deserialize().into_diagnostic()?;
            let mut secret = Vec::new();
            // Who refused may keep the file open, and has nothing for it.
            if reply == Reply::Given.number() {
                let read = ours.take(Self::LONGEST).read_to_end(&mut secret);
                let read = read.into_diagnostic().wrap_err("reading the secret")?;
                if read as u64 == Self::LONGEST {
                    return Err(miette!("the secret is too long"));
                }
            }
            let answer = Answer { reply, secret };
            return answer.write(machine).into_diagnostic();
        }
        Err(miette!("the app's session bus ended"))
    }
}
