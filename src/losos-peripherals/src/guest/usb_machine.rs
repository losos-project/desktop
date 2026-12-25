//! The USB machine: its reports of what is plugged in, and the streams it
//! exports.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::thread;

use crossbeam_channel::{bounded, select};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::{EVENTS, EXPORT};
use crate::uevent;
use crate::usb::{is_busid, Device};
use crate::usbip;
use crate::vsock::Listener;

/// One line on the event port.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Report {
    Add(Device),
    Remove(String),
}

fn devices() -> impl Iterator<Item = Device> {
    fs::read_dir("/sys/bus/usb/devices")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Device::read(&e.path()).ok())
}

fn send(to: &mut File, report: &Report) -> io::Result<()> {
    let mut line = serde_json::to_vec(report).map_err(io::Error::other)?;
    line.push(b'\n');
    to.write_all(&line)
}

/// The USB machine: reports its devices, and exports them on request.
///
/// # Errors
/// When its ports or the kernel's events cannot be listened on.
pub fn usb_machine() -> io::Result<()> {
    let events = Listener::bind(EVENTS)?;
    let export = Listener::bind(EXPORT)?;
    let kernel = uevent::Socket::open()?;
    let (reports, reported) = bounded::<Report>(64);
    let (subscribers, subscribed) = bounded::<File>(4);

    thread::scope(|s| {
        // The kernel's events, as reports.
        s.spawn(move || loop {
            let ev = match kernel.next() {
                Ok(ev) => ev,
                Err(e) if uevent::Event::lost(&e) => {
                    warn!("missed device events");
                    continue;
                }
                Err(e) => {
                    warn!(error = %e, "cannot read device events");
                    return;
                }
            };
            let Some(busid) = ev.usb_device().filter(|n| is_busid(n)) else {
                continue;
            };
            let path = Path::new("/sys").join(ev.get("DEVPATH").trim_start_matches('/'));
            match ev.get("ACTION") {
                // Read on a thread of its own: the kernel holds a device's
                // lock while it is being set up, and its name waits for
                // that, so one device slow to come up must not keep the
                // ones after it from being seen.
                "add" => {
                    let reports = reports.clone();
                    let busid = busid.to_owned();
                    s.spawn(move || match Device::read(&path) {
                        Ok(d) => {
                            info!(busid, name = %d.name, "plugged in");
                            let _ = reports.send(Report::Add(d));
                        }
                        Err(e) => warn!(busid, error = %e, "cannot read a new device"),
                    });
                }
                "remove" => {
                    info!(busid, "pulled out");
                    if reports.send(Report::Remove(busid.to_owned())).is_err() {
                        return;
                    }
                }
                _ => {}
            }
        });

        // Who listens: the router, normally once, again after it restarts.
        s.spawn(move || loop {
            match events.accept() {
                Ok(conn) => {
                    if subscribers.send(conn).is_err() {
                        return;
                    }
                }
                Err(e) => warn!(error = %e, "cannot take a connection"),
            }
        });

        s.spawn(move || {
            let mut listening: Vec<File> = Vec::new();
            loop {
                select! {
                    recv(subscribed) -> conn => {
                        let Ok(mut conn) = conn else { return };
                        if devices().try_for_each(|d| send(&mut conn, &Report::Add(d))).is_ok() {
                            info!("the router is listening");
                            listening.push(conn);
                        }
                    }
                    recv(reported) -> report => {
                        let Ok(report) = report else { return };
                        listening.retain_mut(|conn| send(conn, &report).is_ok());
                    }
                }
            }
        });

        // Requests for a device's stream, one connection each.
        loop {
            let mut conn = match export.accept() {
                Ok(conn) => conn,
                Err(e) => {
                    warn!(error = %e, "cannot take a connection");
                    continue;
                }
            };
            s.spawn(move || {
                if let Err(e) = serve_export(&mut conn) {
                    warn!(error = %e, "cannot export a device");
                }
            });
        }
    })
}

fn serve_export(conn: &mut File) -> io::Result<()> {
    let line = usbip::read_line(conn)?;
    let busid = line
        .strip_prefix("export ")
        .filter(|b| is_busid(b))
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, format!("not a request: {line}"))
        })?;
    let device = Device::read(&Path::new("/sys/bus/usb/devices").join(busid))?;
    usbip::export(busid, device.devid(), device.speed_code(), conn)?;
    info!(busid, name = %device.name, "exported");
    Ok(())
}
