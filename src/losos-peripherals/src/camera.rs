//! Cameras on the host, from the machines that drive them
//! (docs/peripherals.md, "Cameras").
//!
//! A camera's disposable machine has its driver and turns whatever the
//! camera gives into raw frames of one size and format (guest/camera.rs,
//! `camera_machine`). The router makes a socket on the host for each such
//! machine (host.rs, bridges), and `cameras` gives each socket a camera
//! apps can open: a v4l2loopback device, named for the camera, which it
//! writes the machine's frames to. Only while an app is reading it, which
//! v4l2loopback says with its client usage event, is there a stream from
//! the machine at all, so the camera is on, and its light, only then.
//!
//! The device is made with v4l2loopback's exclusive capabilities, so it is
//! a capture device to apps, which is what browsers look for, once this
//! has set its format and written a frame; a black one stands in whenever
//! the camera is off.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::Path;
use std::thread;
use std::time::Duration;

mod loopback;
mod running;
mod stream;
mod v4l2;

use loopback::Loopback;
use running::Running;

/// What every camera machine sends: 1280x720 YUYV at 30 frames a second,
/// a size every app takes and every camera can be scaled to.
pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 720;
pub const FPS: u32 = 30;
pub const FRAME: usize = (WIDTH * HEIGHT * 2) as usize;

/// What the host asks a camera machine, one line per connection.
pub const NAME: &str = "name";
pub const STREAM: &str = "stream";

/// A camera's name, as a machine says it, reduced to what any app shows
/// plainly and to what v4l2loopback keeps of a label.
#[must_use]
pub fn label(name: &str) -> String {
    let plain: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " ._()-".contains(*c))
        .collect();
    let plain = plain.trim();
    let plain = if plain.is_empty() { "Camera" } else { plain };
    plain.chars().take(31).collect()
}

/// A frame of black, which apps see while the camera is off.
#[must_use]
pub fn black() -> Vec<u8> {
    [0x10u8, 0x80].repeat(FRAME / 2)
}

fn sockets(dir: &Path) -> HashSet<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_socket()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// The host's cameras: one for each camera machine's socket in `dir`, made
/// as the socket comes and removed as it goes.
///
/// # Errors
/// When v4l2loopback's control device cannot be opened.
pub fn cameras(dir: &Path) -> io::Result<()> {
    // Devices left from before a restart, which only this makes, as the
    // module makes none: v4l2loopback's are the virtual video devices.
    let control = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/v4l2loopback")?;
    for e in fs::read_dir("/sys/devices/virtual/video4linux")
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = e.file_name();
        let Some(nr) = name
            .to_str()
            .and_then(|n| n.strip_prefix("video")?.parse::<i32>().ok())
        else {
            continue;
        };
        drop(Loopback {
            control: control.try_clone()?,
            nr,
        });
    }
    let mut running: HashMap<String, Running> = HashMap::new();
    // The router clears and makes `dir` again as it starts, so it is looked
    // at every second rather than watched.
    loop {
        let present = sockets(dir);
        running.retain(|name, _| present.contains(name));
        for name in present {
            running
                .entry(name)
                .or_insert_with_key(|name| Running::start(dir.join(name)));
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_plain_and_fit_v4l2loopback() {
        assert_eq!(label("LosOS Test Camera\n"), "LosOS Test Camera");
        assert_eq!(label("Caméra\tHD\u{1b}\n"), "CamraHD");
        assert_eq!(label("\n"), "Camera");
        assert_eq!(label(&"x".repeat(40)).len(), 31);
    }

    #[test]
    fn a_black_frame_is_one_frame_of_yuyv_black() {
        let black = black();
        assert_eq!(black.len(), FRAME);
        assert_eq!(&black[..4], &[0x10, 0x80, 0x10, 0x80]);
    }
}
