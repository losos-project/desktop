//! Running systemd's programs, and stopping homectl before it asks for a
//! password itself.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::OnceLock,
};

use nix::{
    sys::signal::{kill, Signal},
    unistd::Pid,
};

use crate::Error;

/// Where systemd's programs are, when the PAM stack says (`bin=`): a login
/// screen's PATH is whatever its display manager was started with.
static BIN: OnceLock<PathBuf> = OnceLock::new();

/// Takes systemd's programs from `dir` from now on.
pub fn use_bin(dir: &str) {
    let _ = BIN.set(PathBuf::from(dir));
}

pub(super) fn tool(name: &str) -> Command {
    Command::new(
        BIN.get()
            .map_or_else(|| PathBuf::from(name), |dir| dir.join(name)),
    )
}

/// What homectl says on stderr just before it asks for a password itself.
/// `--no-ask-password` only stops polkit's prompt: after homed refuses a
/// password, homectl asks again through the password agent, which waits
/// with no end. So the bridge stops it on these.
const ASKS_AGAIN: &[&str] = &[
    "please try again",
    "please enter password",
    "incorrect or not sufficient",
];

/// Whether homectl's stderr line `line` means it is about to ask. A weak
/// password named later in a line is a warning, and homectl goes on.
pub(crate) fn asks_again(line: &str) -> bool {
    let line = line.trim().to_ascii_lowercase();
    line.starts_with("password too weak") || ASKS_AGAIN.iter().any(|m| line.contains(m))
}

/// The longest one homectl call may take: creating a LUKS home on a slow
/// disk is the slowest thing it does here.
const HOMECTL_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(5);

/// Runs homectl with `args`, the secrets in its environment as homectl
/// reads them, and never a prompt: if it starts asking ([`asks_again`]),
/// or runs past [`HOMECTL_TIMEOUT`], it is stopped and the call fails.
pub(crate) fn homectl(args: &[String], env: &[(&str, &str)]) -> Result<(), Error> {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;

    let verb = args.first().map_or("", String::as_str).to_owned();
    let mut child = tool("homectl")
        .arg("--no-ask-password")
        .args(args)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::new(format!("cannot run homectl: {e}")))?;
    let stderr = child.stderr.take().expect("stderr is piped");
    let (lines, seen) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                break;
            }
        }
    });

    let deadline = std::time::Instant::now() + HOMECTL_TIMEOUT;
    let mut last = String::new();
    let stopped = loop {
        match seen.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(line) => {
                if asks_again(&line) {
                    break Some(line.trim().to_owned());
                }
                if !line.trim().is_empty() {
                    line.trim().clone_into(&mut last);
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            // stderr closed: homectl is ending.
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
        }
        if std::time::Instant::now() >= deadline {
            break Some(format!("no answer in {}s", HOMECTL_TIMEOUT.as_secs()));
        }
        if let Ok(Some(_)) = child.try_wait() {
            break None;
        }
    };
    if let Some(why) = stopped {
        stop(&mut child);
        return Err(Error::new(format!("homectl {verb} failed: {why}")));
    }
    // Whatever stderr still held after the last line was read.
    while let Ok(line) = seen.try_recv() {
        if !line.trim().is_empty() {
            line.trim().clone_into(&mut last);
        }
    }
    let status = child
        .wait()
        .map_err(|e| Error::new(format!("homectl {verb}: {e}")))?;
    if status.success() {
        return Ok(());
    }
    Err(Error::new(format!(
        "homectl {verb} failed: {}",
        if last.is_empty() {
            "no reason given"
        } else {
            &last
        }
    )))
}

/// Ends homectl: SIGTERM, which takes its question back off the console,
/// then SIGKILL if it lingers.
fn stop(child: &mut std::process::Child) {
    let Ok(pid) = i32::try_from(child.id()) else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    // The pid is our own child's, not yet waited for, so it cannot have been
    // reused.
    let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
    for _ in 0..50 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}
