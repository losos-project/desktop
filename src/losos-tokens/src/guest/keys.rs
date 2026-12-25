//! The machine's copies of the host's security keys, made through uhid.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::sync::Mutex;

use crossbeam_channel::bounded;
use miette::{bail, IntoDiagnostic, Result, WrapErr};
use tracing::info;
use vsock::{VsockAddr, VsockStream};

use losos_tokens::{uhid, Frame, KEYS_PORT, RELAYED_PHYS};

use super::localhost::announce;
use crate::options::GuestOptions;

/// Holds a connection to the host's keys, and a copy of each key while it
/// lasts. Every copy goes when the connection does. The same connection
/// tells the host which of the served ports something listens on.
pub(super) fn keys_from_host(options: &GuestOptions) -> Result<()> {
    let host_cid = options.host_cid;
    let stream = VsockStream::connect(&VsockAddr::new(host_cid, KEYS_PORT))
        .into_diagnostic()
        .wrap_err("cannot reach the host's security keys")?;
    info!("connected to the host's security keys");
    let to_host = Mutex::new(stream.try_clone().into_diagnostic()?);
    let mut from_host = stream;
    let mut copies: BTreeMap<u8, File> = BTreeMap::new();
    let to_host = &to_host;
    // Nothing is ever sent: dropping it stops the thread that looks at
    // the served ports.
    let (_looking, stop) = bounded::<()>(0);
    let result = std::thread::scope(|scope| -> Result<()> {
        if !options.serve.is_empty() {
            scope.spawn(move || announce(options, to_host, stop));
        }
        let result = (|| -> Result<()> {
            while let Some(frame) = Frame::read(&mut from_host).into_diagnostic()? {
                match frame {
                    Frame::Add {
                        key,
                        vendor,
                        product,
                        name,
                    } => {
                        let device = make_copy(&name, vendor, product)?;
                        let events = device.try_clone().into_diagnostic()?;
                        info!(key, %name, "the host's security key is here");
                        if let Some(old) = copies.insert(key, device) {
                            destroy(old);
                        }
                        scope.spawn(move || read_copy(key, events, to_host));
                    }
                    Frame::Remove { key } => {
                        if let Some(old) = copies.remove(&key) {
                            info!(key, "the host's security key is gone");
                            destroy(old);
                        }
                    }
                    Frame::Report { key, report } => {
                        if let Some(copy) = copies.get_mut(&key) {
                            copy.write_all(&uhid::input(&report)).into_diagnostic()?;
                        }
                    }
                    Frame::Serves { .. } | Frame::Stopped { .. } => {
                        bail!("the host cannot say that")
                    }
                }
            }
            Ok(())
        })();
        // The copies' readers end when their devices do.
        for (_, copy) in std::mem::take(&mut copies) {
            destroy(copy);
        }
        let _ = to_host.lock().unwrap().shutdown(Shutdown::Both);
        drop(_looking);
        result
    });
    info!("lost the host's security keys");
    result
}

fn make_copy(name: &str, vendor: u32, product: u32) -> Result<File> {
    let mut device = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/uhid")
        .into_diagnostic()
        .wrap_err("cannot open /dev/uhid")?;
    device
        .write_all(&uhid::create(name, RELAYED_PHYS, vendor, product))
        .into_diagnostic()
        .wrap_err("cannot make a copy of the security key")?;
    Ok(device)
}

fn destroy(mut copy: File) {
    let _ = copy.write_all(&uhid::destroy());
}

/// Passes what programs here write to copy `key` on to the host, and turns
/// down the report requests a FIDO key never answers.
fn read_copy(key: u8, mut device: File, to_host: &Mutex<VsockStream>) {
    let mut event = vec![0u8; uhid::EVENT_LEN];
    loop {
        match device.read(&mut event) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        match uhid::kind(&event) {
            Some(uhid::OUTPUT) => {
                if let Some(report) = uhid::output(&event) {
                    let frame = Frame::Report { key, report }.encode();
                    if to_host.lock().unwrap().write_all(&frame).is_err() {
                        return;
                    }
                }
            }
            Some(uhid::GET_REPORT | uhid::SET_REPORT) => {
                if let Some(reply) = uhid::refuse(&event) {
                    let _ = device.write_all(&reply);
                }
            }
            // The kernel's last word once the copy is destroyed.
            Some(uhid::STOP) => return,
            _ => {}
        }
    }
}
