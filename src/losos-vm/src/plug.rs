//! Devices plugged into a running machine and out of it again.

use std::{
    fs::OpenOptions,
    os::fd::AsFd,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{Error, Monitor, Result};

/// A network card: the machine's end of the host's port `port`, a tap device
/// that is this machine's user's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Card<'a> {
    port: &'a str,
    mac: &'a str,
}

impl<'a> Card<'a> {
    /// The card on the host's port `port`, by which it is unplugged again
    /// too, with the MAC address `mac`, which the machine knows it by.
    #[must_use]
    pub fn new(port: &'a str, mac: &'a str) -> Card<'a> {
        Card { port, mac }
    }

    /// What QEMU calls the host's end of the card on `port`.
    fn net(port: &str) -> String {
        format!("net-{port}")
    }
}

/// A device on one of the host's USB ports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UsbDevice {
    bus: u32,
    number: u32,
}

impl UsbDevice {
    /// The device with the number `number` on the bus `bus`. One that is
    /// plugged in again gets another number.
    #[must_use]
    pub fn new(bus: u32, number: u32) -> UsbDevice {
        UsbDevice { bus, number }
    }

    fn id(self) -> String {
        format!("usb-{}-{}", self.bus, self.number)
    }
}

/// How many empty PCI Express ports a machine that is given cards or folders
/// while it runs has: `free0` and on, as its unit names them.
enum Ports {}

impl Ports {
    fn names() -> impl Iterator<Item = String> {
        (0..4).map(|n| format!("free{n}"))
    }
}

impl Monitor {
    /// Plugs `card` in. One that is in already is left alone.
    ///
    /// # Errors
    /// QEMU refuses, or has no free port for it.
    pub fn plug_card(&mut self, card: Card) -> Result<()> {
        if self.has(card.port)? {
            return Ok(());
        }
        // The host's end, if an earlier call was ended before the card was in.
        self.let_go(card.port)?;
        let net = Card::net(card.port);
        self.run(
            "netdev_add",
            &json!({
                "type": "tap", "id": net, "ifname": card.port,
                "script": "no", "downscript": "no",
            }),
        )?;
        let plugged = self.plug_into_free_port(&json!({
            "driver": "virtio-net-pci", "id": card.port, "netdev": net,
            "mac": card.mac, "romfile": "",
        }));
        if plugged.is_err() {
            self.run("netdev_del", &json!({ "id": net }))?;
        }
        plugged
    }

    /// Plugs `device` into the first of the machine's empty ports.
    pub(crate) fn plug_into_free_port(&mut self, device: &Value) -> Result<()> {
        for port in Ports::names() {
            let mut device = device.clone();
            device["bus"] = Value::from(port);
            match self.run("device_add", &device) {
                Err(Error::Refused { description, .. })
                    if description.contains("already in use")
                        || description.contains("not available")
                        || description.contains("already occupied") => {}
                plugged => return plugged.map(drop),
            }
        }
        Err(Error::NoPort)
    }

    /// Unplugs the card on `port`. One that is gone already is no failure.
    ///
    /// # Errors
    /// QEMU refuses for another reason, or the machine does not let it go.
    pub fn unplug_card(&mut self, port: &str) -> Result<()> {
        self.unplug(port)?;
        self.let_go(port)
    }

    /// Lets go of the host's end of the card on `port`, if there is one.
    fn let_go(&mut self, port: &str) -> Result<()> {
        match self.run("netdev_del", &json!({ "id": Card::net(port) })) {
            Err(error) if !error.is_missing_device() => Err(error),
            _ => Ok(()),
        }
    }

    /// Plugs a host port's device in: opened here, so that QEMU's user needs
    /// no right to it.
    ///
    /// # Errors
    /// The device is gone, or QEMU refuses.
    pub fn plug_usb(&mut self, device: UsbDevice) -> Result<()> {
        let node = format!("/dev/bus/usb/{:03}/{:03}", device.bus, device.number);
        let file = OpenOptions::new().read(true).write(true).open(node)?;
        let handed = self.run_with("add-fd", &json!({}), file.as_fd())?;
        let set = &handed["fdset-id"];
        let plugged = self.run(
            "device_add",
            &json!({
                "driver": "usb-host", "id": device.id(), "bus": "usb.0",
                "hostdevice": format!("/dev/fdset/{set}"),
            }),
        );
        // QEMU has its own copy by now, or has no use for this one.
        self.run("remove-fd", &json!({ "fdset-id": set }))?;
        plugged.map(drop)
    }

    /// Unplugs it again. One that is gone already is no failure.
    ///
    /// # Errors
    /// QEMU refuses for another reason, or the machine does not let it go.
    pub fn unplug_usb(&mut self, device: UsbDevice) -> Result<()> {
        self.unplug(&device.id())
    }

    /// Asks for the device back, again every few seconds: a machine that is
    /// still starting does not hear the first time.
    pub(crate) fn unplug(&mut self, id: &str) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            match self.run("device_del", &json!({ "id": id })) {
                Err(error) if error.is_missing_device() => return Ok(()),
                // Asked for already, and not let go of yet.
                Err(Error::Refused { description, .. }) if description.contains("unplug") => {}
                answer => drop(answer?),
            }
            if self.happens("DEVICE_DELETED", id, Duration::from_secs(5))? {
                return Ok(());
            }
        }
        Err(Error::Refused {
            class: "GenericError".to_owned(),
            description: format!("the machine does not let go of {id}"),
        })
    }

    pub(crate) fn has(&mut self, id: &str) -> Result<bool> {
        let devices = self.run("qom-list", &json!({ "path": "/machine/peripheral" }))?;
        Ok(devices
            .as_array()
            .is_some_and(|all| all.iter().any(|device: &Value| device["name"] == id)))
    }
}
