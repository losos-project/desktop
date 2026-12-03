//! The IPC socket: JSON lines, one thread per connection, every request
//! answered on the event loop through a calloop channel.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener, net::UnixStream},
    path::Path,
    sync::mpsc,
};

use miette::{IntoDiagnostic, WrapErr};
use smithay::reexports::calloop::{
    LoopHandle,
    channel::{self, Channel},
};

use super::state::State;
use crate::ipc::{Command, Reply, Request, decode_request, encode_line};

/// One request on its way to the event loop, with where its reply goes.
pub struct IpcMessage {
    pub request: Request,
    pub reply: mpsc::Sender<String>,
}

pub fn start(path: &Path, handle: &LoopHandle<'static, State>) -> miette::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err).into_diagnostic().wrap_err("removing a stale IPC socket"),
    }
    let listener = UnixListener::bind(path)
        .into_diagnostic()
        .wrap_err_with(|| format!("binding the IPC socket {}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .into_diagnostic()
        .wrap_err("restricting the IPC socket to its owner")?;

    let (tx, rx): (channel::Sender<IpcMessage>, Channel<IpcMessage>) = channel::channel();
    handle
        .insert_source(rx, |event, _, state| {
            if let channel::Event::Msg(msg) = event {
                answer(state, msg);
            }
        })
        .map_err(|err| miette::miette!("inserting the IPC channel into the loop: {err}"))?;

    std::thread::Builder::new()
        .name("ipc-accept".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let tx = tx.clone();
                        if let Err(err) = std::thread::Builder::new()
                            .name("ipc-conn".into())
                            .spawn(move || serve(stream, tx))
                        {
                            tracing::warn!(%err, "could not start an IPC connection thread");
                        }
                    }
                    Err(err) => tracing::warn!(%err, "IPC accept failed"),
                }
            }
        })
        .into_diagnostic()
        .wrap_err("starting the IPC accept thread")?;
    Ok(())
}

fn answer(state: &mut State, msg: IpcMessage) {
    let IpcMessage { request, reply } = msg;
    let id = request.id;
    let result = match request.command {
        Command::Subscribe => {
            state.subscribers.push(reply.clone());
            Ok(serde_json::Value::Null)
        }
        command => state.handle_command(command),
    };
    let reply_value = match result {
        Ok(ok) => Reply::Ok { id, ok },
        Err(error) => Reply::Error { id, error },
    };
    match encode_line(&reply_value) {
        Ok(line) => {
            let _ = reply.send(line);
        }
        Err(err) => tracing::warn!(%err, "could not encode a reply"),
    }
}

fn serve(stream: UnixStream, tx: channel::Sender<IpcMessage>) {
    let (out_tx, out_rx) = mpsc::channel::<String>();
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(err) => {
            tracing::warn!(%err, "could not clone an IPC stream");
            return;
        }
    };
    let writer_thread = std::thread::spawn(move || {
        for line in out_rx {
            if writer.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
    });
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        match decode_request(&line) {
            Ok(request) => {
                if tx
                    .send(IpcMessage {
                        request,
                        reply: out_tx.clone(),
                    })
                    .is_err()
                {
                    break;
                }
            }
            Err(err) => {
                let reply = Reply::Error {
                    id: 0,
                    error: format!("bad request: {err}"),
                };
                if let Ok(line) = encode_line(&reply) {
                    let _ = out_tx.send(line);
                }
            }
        }
    }
    drop(out_tx);
    let _ = writer_thread.join();
}
