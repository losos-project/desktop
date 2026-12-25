//! The machine's end: takes the host's calls and runs the command for each.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use crossbeam_channel::bounded;
use miette::{bail, IntoDiagnostic, Result, WrapErr};
use tracing::{debug, info, warn};

use losos_vm_call::{
    decode_args, exit_code, read_frame, write_frame, ARGS, EXIT, HOST_CID, PRIVILEGED_PORTS,
    STDERR, STDIN, STDIN_END, STDOUT,
};

/// Runs `command` with `fixed` and then each caller's arguments, for every
/// call from root on the host to vsock `port`.
pub(super) fn serve(port: u32, command: &str, fixed: &[String]) -> Result<()> {
    let listener =
        vsock::VsockListener::bind(&vsock::VsockAddr::new(vsock::VMADDR_CID_ANY, port))
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot listen on vsock port {port}"))?;
    info!(port, command, "taking calls from the host");
    std::thread::scope(|scope| {
        for stream in listener.incoming() {
            let stream = match stream {
                Ok(stream) => stream,
                Err(e) => {
                    warn!(error = %e, "cannot accept");
                    continue;
                }
            };
            let peer = match stream.peer_addr() {
                Ok(peer) => peer,
                Err(e) => {
                    warn!(error = %e, "no peer address");
                    continue;
                }
            };
            // The kernel stamps both on the connection: a machine beside this
            // one, or a host process that is not root, cannot pass.
            if peer.cid() != HOST_CID || !PRIVILEGED_PORTS.contains(&peer.port()) {
                warn!(cid = peer.cid(), port = peer.port(), "refused");
                continue;
            }
            scope.spawn(move || {
                if let Err(e) = run_one(stream, command, fixed) {
                    warn!("{e:?}");
                }
            });
        }
    });
    Ok(())
}

/// One call: its arguments, then its input in, its output out, its status.
fn run_one(stream: vsock::VsockStream, command: &str, fixed: &[String]) -> Result<()> {
    let mut from_host = stream.try_clone().into_diagnostic()?;
    let closer = stream.try_clone().into_diagnostic()?;
    let args = match read_frame(&mut from_host).into_diagnostic()? {
        Some((ARGS, payload)) => decode_args(&payload).into_diagnostic()?,
        _ => bail!("a call that did not start with its arguments"),
    };
    debug!(command, ?args, "call");
    let mut child = Command::new(command)
        .args(fixed)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot run {command}"))?;
    let mut stdin = child.stdin.take();
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let child = Mutex::new(child);

    // One writer, so frames from the two pipes never interleave inside each
    // other. Bounded: a host that stops reading stalls the command's output,
    // as a full pipe would.
    let (frames, queue) = bounded::<(u8, Vec<u8>)>(16);
    std::thread::scope(|scope| {
        let mut to_host = stream;
        let writer = scope.spawn(move || {
            for (tag, payload) in queue {
                if write_frame(&mut to_host, tag, &payload).is_err() {
                    break;
                }
            }
        });
        let pump = |pipe: &mut dyn Read, tag: u8, frames: crossbeam_channel::Sender<_>| {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if frames.send((tag, buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                }
            }
        };
        let (out_frames, err_frames) = (frames.clone(), frames.clone());
        let outputs = [
            scope.spawn(move || pump(&mut out, STDOUT, out_frames)),
            scope.spawn(move || pump(&mut err, STDERR, err_frames)),
        ];

        // The caller's input, and after it the caller hanging up: a call
        // whose caller went away (Ctrl-C on `nmcli monitor`) stops its
        // command rather than running on with nobody to read it.
        let child = &child;
        scope.spawn(move || {
            loop {
                match read_frame(&mut from_host) {
                    Ok(Some((STDIN, data))) => {
                        if let Some(pipe) = stdin.as_mut() {
                            if pipe.write_all(&data).is_err() {
                                stdin = None;
                            }
                        }
                    }
                    Ok(Some((STDIN_END, _))) => stdin = None,
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => {
                        stop(&mut child.lock().unwrap());
                        break;
                    }
                }
            }
        });

        for output in outputs {
            let _ = output.join();
        }
        let status = child.lock().unwrap().wait();
        let code = status.map(exit_code).unwrap_or(1);
        let _ = frames.send((EXIT, code.to_be_bytes().to_vec()));
        drop(frames);
        let _ = writer.join();
        // Ends the input thread's read, whatever the host does next.
        let _ = closer.shutdown(std::net::Shutdown::Both);
    });
    Ok(())
}

/// Stops a call's command if it still runs.
fn stop(child: &mut Child) {
    if let Ok(None) = child.try_wait() {
        let _ = child.kill();
    }
}
