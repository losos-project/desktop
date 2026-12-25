//! The control socket, which `losos-netd nmcli`, `apply` and `edge` ask.

use std::io::{self, BufRead, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::time::Duration;

use losos_netd::nmcli::{self, Request};
use losos_netd::CONTROL;
use tracing::debug;

use super::answers::handle;
use super::{Shared, Way};

/// Answers `losos-netd nmcli` on the control socket.
pub fn serve(shared: &Arc<Shared>) -> io::Result<()> {
    let _ = std::fs::remove_file(CONTROL);
    let listener = UnixListener::bind(CONTROL)?;
    for stream in listener.incoming().flatten() {
        let shared = Arc::clone(shared);
        std::thread::spawn(move || {
            if let Err(e) = answer(&shared, stream) {
                debug!(error = %e, "a control connection");
            }
        });
    }
    Ok(())
}

/// A request is the arguments, each ended by a NUL, an empty one, then the
/// passwd-file's text. The answer is the exit status on a line, then what
/// to print: stdout for 0, the error for anything else.
fn answer(shared: &Shared, mut stream: UnixStream) -> io::Result<()> {
    let mut input = Vec::new();
    stream.read_to_end(&mut input)?;
    let (args_part, secret) = match input.windows(2).position(|w| w == b"\0\0") {
        Some(at) => (&input[..=at], &input[at + 2..]),
        None => (&input[..], &[][..]),
    };
    let args: Vec<String> = args_part
        .split(|b| *b == 0)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    if args.first().map(String::as_str) == Some(crate::APPLY) {
        let (code, text) = apply(shared);
        return reply(&mut stream, code, &text);
    }
    if args.first().map(String::as_str) == Some(crate::EDGE) {
        return match args.get(1).map(String::as_str) {
            Some("status") => reply(&mut stream, 0, &format!("{}\n", shared.edge.status_json())),
            // Nothing while there is no file for the gateway: the host
            // then takes its copy away.
            Some("chain") => match shared.edge.chain_json() {
                Some(json) => reply(&mut stream, 0, &format!("{json}\n")),
                None => reply(&mut stream, 3, "no edge to leave Tor through"),
            },
            _ => reply(&mut stream, 2, "usage: losos-netd edge status|chain"),
        };
    }
    let command = match nmcli::parse(&args) {
        Ok(c) => c,
        Err(e) => return reply(&mut stream, 2, &e),
    };
    if command.request == Request::Monitor {
        return monitor(shared, stream);
    }
    let secret = String::from_utf8_lossy(secret).into_owned();
    match handle(shared, &command, &secret) {
        Ok(text) => reply(&mut stream, 0, &text),
        Err((code, text)) => reply(&mut stream, code, &text),
    }
}

/// `losos-netd apply`: a look now, and whether schizo mode is then what the
/// host asks for. The host's schizo service fails, and says so, until it is.
fn apply(shared: &Shared) -> (i32, String) {
    let mut state = shared.state.lock().unwrap();
    state.tick();
    let wanted = state
        .config
        .host
        .as_ref()
        .is_some_and(|h| h.join("schizo").exists());
    if state.schizo == Some(wanted) && state.tor == Way::new(wanted) {
        (0, String::new())
    } else {
        (
            1,
            format!(
                "schizo mode is not {} yet: the gateway's link is not here",
                if wanted { "on" } else { "off" }
            ),
        )
    }
}

fn reply(stream: &mut UnixStream, code: i32, text: &str) -> io::Result<()> {
    stream.write_all(format!("{code}\n{text}").as_bytes())
}

fn monitor(shared: &Shared, mut stream: UnixStream) -> io::Result<()> {
    stream.write_all(b"0\n")?;
    let mut seen = shared.state.lock().unwrap().generation;
    loop {
        let lines: Vec<String> = {
            let state = shared.state.lock().unwrap();
            let (state, _) = shared
                .changed
                .wait_timeout_while(state, Duration::from_secs(30), |s| s.generation == seen)
                .unwrap();
            let new = usize::try_from(state.generation - seen).unwrap_or(usize::MAX);
            seen = state.generation;
            let start = state.changes.len().saturating_sub(new);
            state.changes[start..].to_vec()
        };
        for line in lines {
            stream.write_all(format!("{line}\n").as_bytes())?;
        }
        // A caller that went away is found by the next write.
        stream.flush()?;
    }
}

/// Lines of `nmcli monitor` from the daemon, for the client.
pub fn read_lines(stream: UnixStream, mut each: impl FnMut(&str) -> bool) {
    for line in io::BufReader::new(stream).lines() {
        match line {
            Ok(line) if each(&line) => {}
            _ => break,
        }
    }
}
