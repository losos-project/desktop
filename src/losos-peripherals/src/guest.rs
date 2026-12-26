//! The machines' halves.
//!
//! The USB machine (`usb-machine`) holds the controllers passed through to
//! it, and says what is plugged into them: whoever connects to its event
//! port is sent a line for every device there now and every one that comes
//! or goes after. When the router has decided where a device goes, it asks
//! the export port for it and gets the device's USB/IP stream.
//!
//! Every machine that is given devices (`receiver`) plugs them into its
//! virtual controller when the router connects to its attach port with a
//! stream from the USB machine behind it.
//!
//! A disposable machine that is NixOS rather than BusyBox, for a device
//! that needs a whole stack such as a sound card, also lets the host reach
//! that stack (`forward`): each connection to a port of its own is joined
//! to a local socket, such as its sound server's.
//!
//! A camera's machine (`camera-machine`) says its camera's name, and
//! streams it, to the host, which makes a camera of it apps can use
//! (camera.rs).
//!
//! All of them listen on vsock, which only the host can reach, and only the
//! host's root at that (vsock.rs).

use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;

use tracing::{info, warn};

use crate::splice::splice;
use crate::usbip;
use crate::vsock::Listener;

mod bluetooth;
mod camera;
mod usb_machine;

pub use bluetooth::{bluetooth_machine, Answer, Request, COMMAND};
pub use camera::camera_machine;
pub use usb_machine::{usb_machine, Report};

/// The USB machine's ports: devices' streams, and what is plugged in.
pub const EXPORT: u32 = 3240;
pub const EVENTS: u32 = 3241;
/// A receiving machine's.
pub const ATTACH: u32 = 3242;
/// A sound card's machine's sound server.
pub const SOUND: u32 = 3244;
/// A camera's machine's camera (camera.rs).
pub const CAMERA: u32 = 3246;

/// A machine that is given devices: plugs each stream it is sent into its
/// virtual controller.
///
/// # Errors
/// When its port cannot be listened on.
pub fn receiver() -> io::Result<()> {
    let attach = Listener::bind(ATTACH)?;
    loop {
        let mut conn = match attach.accept() {
            Ok(conn) => conn,
            Err(e) => {
                warn!(error = %e, "cannot take a connection");
                continue;
            }
        };
        let attached = usbip::read_line(&mut conn).and_then(|line| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next(), words.next()) {
                (Some("attach"), Some(devid), Some(speed)) => {
                    let parse = |w: &str| {
                        w.parse::<u32>()
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
                    };
                    usbip::attach(&conn, parse(devid)?, parse(speed)?)
                }
                _ => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("not a request: {line}"),
                )),
            }
        });
        // The kernel holds the stream now, if it took it; this end closes.
        match attached {
            Ok(port) => info!(port, "plugged in a device"),
            Err(e) => warn!(error = %e, "cannot plug in a device"),
        }
    }
}

/// A service of a disposable machine's that the host reaches: every
/// connection to `port` joined to the local socket `to`.
///
/// # Errors
/// When `port` cannot be listened on.
pub fn forward(port: u32, to: &Path) -> io::Result<()> {
    let listener = Listener::bind(port)?;
    info!(port, to = %to.display(), "forwarding");
    thread::scope(|s| loop {
        let conn = match listener.accept() {
            Ok(conn) => conn,
            Err(e) => {
                warn!(error = %e, "cannot take a connection");
                continue;
            }
        };
        s.spawn(move || match UnixStream::connect(to) {
            Ok(local) => splice(&conn, &local),
            Err(e) => warn!(to = %to.display(), error = %e, "cannot reach the service"),
        });
    })
}
