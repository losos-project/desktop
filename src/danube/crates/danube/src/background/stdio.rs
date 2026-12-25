//! The background's two pipes to derisk: frames out on what was stdout,
//! `show` and `hide` in on stdin.

use std::convert::Infallible;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::time::Duration;

use crossbeam_channel::Receiver;
use tracing::info;

use crate::frame::Frame;
use crate::shared::{Command, Commands};

/// Moves stdout to a descriptor of the frames' own and points descriptor
/// 1 at stderr. WebKit's processes inherit stdout, and a web process
/// writes to it (a page's console, with tracing on): in the stream, that
/// would be read as a frame. Called before WebKit starts.
pub fn take_stdout() -> std::io::Result<File> {
    // SAFETY: plain descriptor calls; the new one is ours alone, and not
    // inherited by the processes WebKit starts.
    unsafe {
        let frames = libc::fcntl(libc::STDOUT_FILENO, libc::F_DUPFD_CLOEXEC, 3);
        if frames < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(File::from_raw_fd(frames))
    }
}

/// Writes each frame to `out`, what was stdout; quits WebKit once it is
/// gone (derisk stopped the background).
pub(super) fn write_frames(mut out: File, frames: &Receiver<Frame>, commands: &Commands) {
    for image in frames {
        let header = [image.width().to_le_bytes(), image.height().to_le_bytes()].concat();
        let pixels = image.rgba();
        if out
            .write_all(&header)
            .and_then(|()| out.write_all(&pixels))
            .is_err()
        {
            info!("stdout closed; the background is no longer shown");
            commands.send(Command::Quit);
            return;
        }
    }
}

/// Reads `show` and `hide` from stdin; quits WebKit when stdin closes.
/// Polls, so that it also ends when WebKit has stopped by itself, which
/// `stop` disconnecting says.
pub(super) fn read_visibility(commands: &Commands, stop: &Receiver<Infallible>) {
    let stdin = std::io::stdin();
    let fd = stdin.as_raw_fd();
    let mut lines = BufReader::new(stdin.lock());
    let mut line = String::new();
    loop {
        let mut poll = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // A line already read into the buffer would wait for the next
        // write otherwise.
        let ready = if lines.buffer().is_empty() {
            // SAFETY: one pollfd that lives across the call.
            unsafe { libc::poll(&mut poll, 1, 200) }
        } else {
            1
        };
        if ready <= 0 {
            if crate::stopped(stop, Duration::ZERO) {
                return;
            }
            continue;
        }
        line.clear();
        match lines.read_line(&mut line) {
            Ok(0) | Err(_) => {
                commands.send(Command::Quit);
                return;
            }
            Ok(_) => {
                let shown = match line.trim() {
                    "show" => true,
                    "hide" => false,
                    _ => continue,
                };
                commands.send(Command::Shown(shown));
            }
        }
    }
}
