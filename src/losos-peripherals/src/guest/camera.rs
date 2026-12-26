//! A camera's machine: saying its camera's name, and streaming it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::thread;

use tracing::{info, warn};

use super::CAMERA;
use crate::camera;
use crate::vsock::Listener;

/// The camera a camera's machine has: the first video device that is its
/// driver's first, uvcvideo's second being the camera's metadata.
fn capture_device() -> Option<(String, String)> {
    let mut nodes: Vec<_> = fs::read_dir("/sys/class/video4linux")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    nodes.sort();
    nodes.into_iter().find_map(|node| {
        let index = fs::read_to_string(node.join("index")).ok()?;
        (index.trim() == "0").then_some(())?;
        // The camera's own product name; uvcvideo's for the node adds
        // the name of the camera's entity to it.
        let name = fs::read_to_string(node.join("device/../product"))
            .or_else(|_| fs::read_to_string(node.join("name")))
            .ok()?;
        let dev = format!("/dev/{}", node.file_name()?.to_str()?);
        Some((dev, name.trim().to_owned()))
    })
}

/// A camera's machine: says the camera's name to whoever asks, and streams it
/// to whoever asks for that until they hang up. Nothing reads it otherwise.
///
/// # Errors
/// When its port cannot be listened on.
pub fn camera_machine() -> io::Result<()> {
    while capture_device().is_none() {
        thread::sleep(std::time::Duration::from_secs(1));
    }
    let listener = Listener::bind(CAMERA)?;
    info!(port = CAMERA, "a camera to stream");
    thread::scope(|s| loop {
        let conn = match listener.accept() {
            Ok(conn) => conn,
            Err(e) => {
                warn!(error = %e, "cannot take a connection");
                continue;
            }
        };
        s.spawn(move || {
            if let Err(e) = answer_camera(conn) {
                warn!(error = %e, "cannot answer for the camera");
            }
        });
    })
}

fn answer_camera(mut conn: File) -> io::Result<()> {
    let Some((dev, name)) = capture_device() else {
        return Err(io::Error::other("the camera is gone"));
    };
    // The host sends its one line and waits, so nothing past it is lost.
    let mut line = String::new();
    io::BufRead::read_line(&mut io::BufReader::new(&conn), &mut line)?;
    match line.trim() {
        camera::NAME => conn.write_all(format!("{name}\n").as_bytes()),
        camera::STREAM => {
            let (w, h) = (camera::WIDTH, camera::HEIGHT);
            // Whatever the camera gives as camera.rs' one size and format:
            // scaled to fit, the rest black, at a steady rate.
            static TURN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let first = if TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 2 == 0 {
                String::new()
            } else {
                format!("fps={},", camera::FPS)
            };
            info!(first, "TRIAL filter");
            let filter = format!(
                "{first}scale={w}:{h}:force_original_aspect_ratio=decrease,\
                 pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,format=yuyv422"
            );
            info!(dev, "streaming");
            // ffmpeg writes the connection itself, and stops when the host
            // hangs up.
            let status = std::process::Command::new("ffmpeg")
                .args(["-nostdin", "-hide_banner", "-loglevel", "level+verbose", "-stats", "-stats_period", "2"])
                .args(["-f", "v4l2", "-i", &dev, "-vf", &filter])
                .args(["-r", &camera::FPS.to_string(), "-f", "rawvideo", "-"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::from(std::os::fd::OwnedFd::from(conn)))
                .status()?;
            info!(dev, %status, "the stream ended");
            Ok(())
        }
        other => Err(io::Error::other(format!("no such request: {other}"))),
    }
}
