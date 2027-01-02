//! Relaying a device's USB/IP stream from the USB machine to the machine it
//! goes to.

use std::fs::File;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use tracing::{info, warn};

use super::{Delivery, Msg, Router, Source};
use crate::guest::{ATTACH, EXPORT};
use crate::splice::splice;
use crate::usb::Device;
use crate::usbip;
use crate::vsock;

/// Asks the USB machine for a device's stream: the connection, and the
/// device's id and speed for the controller it is plugged into.
pub(super) fn export(usb: u32, busid: &str) -> io::Result<(File, u32, u32)> {
    let mut conn = vsock::connect(usb, EXPORT)?;
    writeln!(conn, "export {busid}")?;
    let line = usbip::read_line(&mut conn)?;
    let mut words = line.split_whitespace();
    match (
        words.next(),
        words.next().and_then(|w| w.parse().ok()),
        words.next().and_then(|w| w.parse().ok()),
    ) {
        (Some("ok"), Some(devid), Some(speed)) => Ok((conn, devid, speed)),
        _ => Err(io::Error::other(format!("the USB machine refused: {line}"))),
    }
}

/// Waits up to `timeout` for machine `cid` to listen on `port`.
pub(crate) fn connect_when_up(cid: u32, port: u32, timeout: Duration) -> io::Result<File> {
    let deadline = Instant::now() + timeout;
    loop {
        match vsock::connect(cid, port) {
            Ok(conn) => return Ok(conn),
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(250)),
            Err(e) => return Err(e),
        }
    }
}

/// A relay for the device of this busid: however it ends, the router hears of
/// it.
struct Ended<'a>(&'a Sender<Msg>, Source, &'a str);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let _ = self.0.send(Msg::RelayEnded(self.1, self.2.to_owned()));
    }
}

/// Carries a device's stream from the USB machine to machine `cid`, until
/// either end closes it: the device is pulled out, or the machine stops.
/// A machine just started takes a while to listen, so the connection to it
/// is tried for up to three minutes.
pub(super) fn relay(usb: u32, cid: u32, device: &Device, machine: &str, events: &Sender<Msg>) {
    let busid = &device.busid;
    let source = Source::UsbMachine(usb);
    let _ended = Ended(events, source, busid);
    let mut to = match connect_when_up(cid, ATTACH, Duration::from_mins(3)) {
        Ok(conn) => conn,
        Err(e) => {
            warn!(busid, machine, error = %e, "the machine never listened for its device");
            return;
        }
    };
    let (from, devid, speed) = match export(usb, busid) {
        Ok(x) => x,
        Err(e) => {
            warn!(busid, error = %e, "cannot export a device");
            return;
        }
    };
    if let Err(e) = writeln!(to, "attach {devid} {speed}") {
        warn!(busid, machine, error = %e, "cannot hand a device over");
        return;
    }
    info!(busid, name = %device.name, machine, "relaying");
    let _ = events.send(Msg::Relayed(source, busid.clone()));
    splice(&from, &to);
    info!(busid, machine, "the relay ended");
}

impl Router {
    pub(super) fn relayed(&mut self, source: Source, busid: String) {
        if let Some(p) = self.placed.get_mut(&(source, busid)) {
            p.delivery = p.delivery.arrived();
        }
    }

    /// The device is still plugged in, or its report of going is on its
    /// way: either way it waits for the next retry, which a removal
    /// cancels.
    pub(super) fn relay_ended(&mut self, source: Source, busid: String) {
        if let Some(p) = self.placed.get_mut(&(source, busid)) {
            p.delivery = Delivery::None;
            p.pending = true;
        }
    }
}
