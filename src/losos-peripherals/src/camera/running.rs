//! One camera while its machine is there: its thread, which streams only
//! while an app uses the device.

use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use losos_device_calls::VideoOutput;
use tracing::{info, warn};

use super::loopback::{set_format, show, subscribe, used, Loopback};
use super::stream::{ask, Stream};
use super::{black, label, FRAME, NAME};

/// One camera: its device for as long as its machine's socket is there,
/// streaming while an app uses it.
fn camera(socket: &Path, stop: &AtomicBool) -> io::Result<()> {
    let mut name = String::new();
    // A name is a few words: a machine that sends more without ending the
    // line is not waited on for memory.
    BufReader::new(ask(socket, NAME)?.take(256)).read_line(&mut name)?;
    let label = label(&name);
    let device = Loopback::add(&label)?;
    let video = OpenOptions::new()
        .read(true)
        .write(true)
        .open(device.path())?;
    let video = VideoOutput::from_node(video)?;
    set_format(&video)?;
    let black = black();
    show(&video, &black)?;
    subscribe(&video)?;
    info!(socket = %socket.display(), device = %device.path().display(), label, "a camera");

    let mut wanted = false;
    let mut stream: Option<Stream> = None;
    let mut frame = vec![0u8; FRAME];
    while !stop.load(Ordering::Relaxed) {
        // While streaming, only a look at the events between frames.
        let wait = if stream.is_some() {
            Duration::ZERO
        } else {
            Duration::from_millis(500)
        };
        if let Some(now) = used(&video, wait)? {
            wanted = now;
        }
        match (&mut stream, wanted) {
            (None, true) => match Stream::start(socket) {
                Ok(started) => {
                    info!(label, "the camera is on");
                    stream = Some(started);
                }
                Err(e) => {
                    warn!(label, error = %e, "cannot reach the camera");
                    thread::sleep(Duration::from_secs(1));
                }
            },
            (Some(_), false) => {
                // Hanging up is what turns the camera off in its machine.
                stream = None;
                show(&video, &black)?;
                info!(label, "the camera is off");
            }
            (Some(from), true) => match from.next(&mut frame) {
                Ok(true) => show(&video, &frame)?,
                Ok(false) => {}
                Err(e) => {
                    warn!(label, error = %e, "the camera's stream ended");
                    stream = None;
                    show(&video, &black)?;
                    thread::sleep(Duration::from_secs(1));
                }
            },
            (None, false) => {}
        }
    }
    info!(label, "the camera is gone");
    Ok(())
}

/// A camera's thread, stopped and waited for when this is dropped.
pub(super) struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    pub(super) fn start(socket: PathBuf) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            thread::spawn(move || {
                if let Err(e) = camera(&socket, &stop) {
                    warn!(socket = %socket.display(), error = %e, "no camera for this machine");
                }
            })
        };
        Running {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
