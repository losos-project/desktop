//! What each connection the host takes is for: a machine's to the keys or the
//! readers, or a program's to a localhost port a machine serves.

use std::io::Write;
use std::net::{Shutdown, TcpListener};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;

use crossbeam_channel::{bounded, Sender};
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{debug, info, warn};
use vsock::{VsockAddr, VsockStream};

use losos_tokens::{Frame, Lease, Services, LOCALHOST_PORT};

use super::machines::{machine_at, Machine};
use super::route::Event;
use super::QUEUE;
use crate::options::HostOptions;
use crate::splice::splice;

/// One machine's connection for keys: frames in become reports for the
/// router, and the router's frames go out.
pub(super) fn serve_keys(
    id: u64,
    stream: VsockStream,
    events: &Sender<Event>,
    options: &HostOptions,
    services: &Mutex<Services<Machine>>,
) -> Result<()> {
    let cid = stream.peer_addr().into_diagnostic()?.cid();
    let Some(name) = machine_at(cid, options)? else {
        info!(cid, "refused: no running machine has this address");
        return Ok(());
    };
    let (queue, outgoing) = bounded::<Frame>(QUEUE);
    events
        .send(Event::MachineJoined(id, name.clone(), queue))
        .into_diagnostic()?;
    let mut writer = stream.try_clone().into_diagnostic()?;
    let mut reader = stream;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            for frame in outgoing {
                if writer.write_all(&frame.encode()).is_err() {
                    break;
                }
            }
            let _ = writer.shutdown(Shutdown::Both);
        });
        loop {
            match Frame::read(&mut reader) {
                Ok(Some(Frame::Report { key, report })) => {
                    let _ = events.send(Event::FromMachine(id, key, report));
                }
                Ok(Some(Frame::Serves { port })) => {
                    info!(machine = %name, port, "the machine serves a localhost port");
                    let machine = Machine {
                        name: name.clone(),
                        cid,
                    };
                    services.lock().unwrap().serve(id, machine, port);
                }
                Ok(Some(Frame::Stopped { port })) => {
                    info!(machine = %name, port, "the machine no longer serves a localhost port");
                    services.lock().unwrap().stop(id, port);
                }
                Ok(Some(other)) => {
                    warn!(machine = %name, frame = ?other, "a machine cannot say that");
                    break;
                }
                Ok(None) => break,
                Err(e) => {
                    warn!(machine = %name, error = %e, "connection ended");
                    break;
                }
            }
        }
        // Dropping the router's sender ends the writer.
        let _ = events.send(Event::MachineGone(id));
        services.lock().unwrap().gone(id);
    });
    Ok(())
}

/// Passes each connection to the host's localhost `port` to the machine
/// that serves it, which hears the port first and then the connection.
pub(super) fn forward<'scope>(
    scope: &'scope std::thread::Scope<'scope, '_>,
    port: u16,
    listener: &TcpListener,
    services: &'scope Mutex<Services<Machine>>,
) {
    for client in listener.incoming() {
        let Ok(client) = client else { continue };
        let Some(machine) = services.lock().unwrap().who(port) else {
            info!(port, "nothing in a machine serves this localhost port");
            continue;
        };
        scope.spawn(move || {
            let reached = VsockStream::connect(&VsockAddr::new(machine.cid, LOCALHOST_PORT))
                .and_then(|mut stream| stream.write_all(&port.to_le_bytes()).map(|()| stream));
            match reached {
                Ok(stream) => {
                    debug!(machine = %machine.name, port, "passing a localhost connection");
                    let _ = splice(&client, &stream);
                }
                Err(e) => {
                    warn!(machine = %machine.name, port, error = %e, "cannot reach the machine");
                }
            }
        });
    }
}

/// One program's connection to pcscd from a machine, passed on if that
/// machine holds the readers or they are free.
pub(super) fn serve_cards(
    stream: &VsockStream,
    lease: &Mutex<Lease>,
    options: &HostOptions,
) -> Result<()> {
    let cid = stream.peer_addr().into_diagnostic()?.cid();
    let Some(name) = machine_at(cid, options)? else {
        info!(cid, "refused: no running machine has this address");
        return Ok(());
    };
    {
        let mut lease = lease.lock().unwrap();
        if !lease.take(&name) {
            info!(
                machine = %name,
                holder = lease.holder().unwrap_or_default(),
                "refused the smart card readers: another machine holds them"
            );
            return Ok(());
        }
    }
    let result = UnixStream::connect(&options.pcscd)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot reach pcscd at {}", options.pcscd.display()))
        .and_then(|pcscd| splice(stream, &pcscd));
    lease.lock().unwrap().give_back(&name);
    result
}
