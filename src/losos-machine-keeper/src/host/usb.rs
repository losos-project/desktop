//! USB devices of the computer's, by their maker and model.

use std::{fs, path::Path};

use crate::{Error, Result, definition::HostUsb};

/// The nodes of USB devices.
pub struct UsbNodes;

impl UsbNodes {
    /// The nodes of the devices among `wanted` that are plugged in.
    ///
    /// # Errors
    /// One that the machine does not start without is not.
    pub fn find(wanted: &[HostUsb]) -> Result<Vec<String>> {
        UsbNodes::under(Path::new("/sys/bus/usb/devices"), wanted)
    }

    pub(crate) fn under(devices: &Path, wanted: &[HostUsb]) -> Result<Vec<String>> {
        let mut nodes = Vec::new();
        for device in wanted {
            let (vendor, product) = device.kind();
            let node = fs::read_dir(devices).ok().and_then(|entries| {
                let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
                paths.sort();
                paths
                    .iter()
                    .find(|path| {
                        UsbNodes::hexadecimal(path, "idVendor") == Some(vendor)
                            && UsbNodes::hexadecimal(path, "idProduct") == Some(product)
                    })
                    .and_then(|path| {
                        let bus = UsbNodes::decimal(path, "busnum")?;
                        let number = UsbNodes::decimal(path, "devnum")?;
                        Some(format!("/dev/bus/usb/{bus:03}/{number:03}"))
                    })
            });
            match node {
                Some(node) if !nodes.contains(&node) => nodes.push(node),
                None if !device.optional() => {
                    return Err(Error::Conflict(format!(
                        "the USB device {vendor:04x}:{product:04x} is not plugged in"
                    )));
                }
                _ => {}
            }
        }
        Ok(nodes)
    }

    fn text(device: &Path, name: &str) -> Option<String> {
        let text = fs::read_to_string(device.join(name)).ok()?;
        Some(text.trim().to_owned())
    }

    fn hexadecimal(device: &Path, name: &str) -> Option<u16> {
        u16::from_str_radix(&UsbNodes::text(device, name)?, 16).ok()
    }

    fn decimal(device: &Path, name: &str) -> Option<u32> {
        UsbNodes::text(device, name)?.parse().ok()
    }
}
