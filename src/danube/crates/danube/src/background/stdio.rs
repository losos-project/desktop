//! The background's two pipes to derisk: frames out on what was stdout,
//! `show` and `hide` in on stdin.

use std::convert::Infallible;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsFd;
use std::time::Duration;

use crossbeam_channel::Receiver;
use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nix::unistd::dup2_stdout;
use tracing::info;

use danube_shared::{frame::Frame, Command, Commands};

/// Moves stdout to a descriptor of the frames' own and points descriptor
/// 1 at stderr. WebKit's processes inherit stdout, and a web process
/// writes to it (a page's console, with tracing on): in the stream, that
/// would be read as a frame. Called before WebKit starts.
pub fn take_stdout() -> std::io::Result<File> {
    // A duplicate is close-on-exec, so the processes WebKit starts do not
    // inherit it.
    let frames = std::io::stdout().as_fd().try_clone_to_owned()?;
    dup2_stdout(std::io::stderr())?;
    Ok(File::from(frames))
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
    let Ok(stdin) = std::io::stdin().as_fd().try_clone_to_owned() else {
        commands.send(Command::Quit);
        return;
    };
    let mut lines = BufReader::new(File::from(stdin));
    let mut line = String::new();
    loop {
        let mut polled = [PollFd::new(lines.get_ref().as_fd(), PollFlags::POLLIN)];
        // A line already read into the buffer would wait for the next
        // write otherwise.
        let ready = if lines.buffer().is_empty() {
            poll(&mut polled, PollTimeout::from(200u8)).is_ok_and(|ready| ready > 0)
        } else {
            true
        };
        if !ready {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    /// What descriptor `fd` refers to.
    fn target(fd: i32) -> std::path::PathBuf {
        std::fs::read_link(format!("/proc/self/fd/{fd}")).unwrap()
    }

    #[test]
    fn frames_get_stdout_and_everything_else_stderr() {
        let stdout = target(1);
        let frames = take_stdout().unwrap();
        let now = target(1);
        dup2_stdout(&frames).unwrap();

        assert_eq!(now, target(2));
        assert_eq!(target(frames.as_raw_fd()), stdout);
        // WebKit's processes must not inherit it.
        let info = format!("/proc/self/fdinfo/{}", frames.as_raw_fd());
        let info = std::fs::read_to_string(info).unwrap();
        let flags = info.lines().find_map(|l| l.strip_prefix("flags:")).unwrap();
        let close_on_exec = 0o2_000_000;
        let flags = i32::from_str_radix(flags.trim(), 8).unwrap();
        assert_eq!(flags & close_on_exec, close_on_exec);
    }
}
