//! What every machine has: how it is spoken to, and its network cards.

use serde_json::json;

use super::{Access, Arguments, Given};
use crate::{
    Error, Result,
    definition::{Address, CardModel, Definition, Extra, UsbController},
};

impl Definition {
    /// The place of the device its definition calls `tag`.
    pub(super) fn place(&self, tag: &str) -> Option<Address> {
        let mut places = self.devices().places().iter();
        places
            .find(|(of, _)| of == tag)
            .map(|(_, address)| *address)
    }
}

impl Arguments {
    /// The monitor, the console, the vsock and the guest agent.
    pub(super) fn channels(&mut self, machine: &Definition, given: &Given) {
        let folder = Arguments::quoted(&given.folder);
        self.say(&[
            // The console goes to the unit's journal.
            "-chardev",
            "stdio,id=console,signal=off",
            "-serial",
            "chardev:console",
            "-chardev",
            &format!("socket,id=monitor,path={folder}/monitor.sock,server=on,wait=off"),
        ]);
        self.json(
            "-object",
            &json!({ "qom-type": "monitor-qmp", "id": "qmp", "chardev": "monitor" }),
        );
        self.json(
            "-object",
            &json!({ "qom-type": "rng-random", "id": "random", "filename": "/dev/urandom" }),
        );
        self.device(
            json!({ "driver": "virtio-rng-pci", "rng": "random" }),
            machine.place("rng"),
        );
        if machine.devices().has(Extra::Balloon) {
            // Pages the machine frees go back to the computer.
            self.device(
                json!({ "driver": "virtio-balloon-pci", "free-page-reporting": true }),
                machine.place("memballoon"),
            );
        }
        if let UsbController::Xhci(address) = machine.devices().ports() {
            // QEMU's own number of ports, four, is soon used up.
            let ports = json!({ "driver": "qemu-xhci", "id": "usb", "p2": 15, "p3": 15 });
            self.device(ports, address);
        }
        if let (Some(cid), Some((_, address))) = (given.cid, machine.devices().vsock()) {
            let device = self.number("/dev/vhost-vsock", Access::Write);
            self.device(
                json!({ "driver": "vhost-vsock-pci", "guest-cid": cid, "vhostfd": device }),
                address,
            );
        }
        if machine.devices().has(Extra::Agent) || machine.devices().has(Extra::Viewer) {
            self.device(
                json!({ "driver": "virtio-serial-pci", "id": "channels" }),
                machine.place("channel"),
            );
        }
        if machine.devices().has(Extra::Agent) {
            self.say(&[
                "-chardev",
                &format!("socket,id=agent,path={folder}/agent.sock,server=on,wait=off"),
            ]);
            self.json(
                "-device",
                &json!({
                    "driver": "virtserialport", "chardev": "agent",
                    "name": "org.qemu.guest_agent.0",
                }),
            );
        }
        if let Some(key) = &given.key {
            let number = self.number(key, Access::Secret);
            self.json(
                "-object",
                &json!({
                    "qom-type": "secret", "id": "key",
                    "file": format!("/proc/self/fd/{number}"),
                }),
            );
        }
    }

    pub(super) fn cards(&mut self, machine: &Definition, given: &Given) -> Result<()> {
        let cards = machine.devices().cards();
        if cards.len() != given.ports.len() {
            return Err(Error::Conflict("a network card has no port".to_owned()));
        }
        for (index, (card, port)) in cards.iter().zip(&given.ports).enumerate() {
            let net = format!("net{index}");
            let mut host = json!({
                "type": "tap", "id": net, "ifname": port, "script": "no", "downscript": "no",
            });
            // The kernel moves its packets, which emulation cannot tell it of.
            if given.kvm && card.model() == CardModel::Virtio {
                host["vhost"] = json!(true);
                host["vhostfd"] = json!(self.number("/dev/vhost-net", Access::Write));
            }
            self.json("-netdev", &host);
            let mut device = json!({
                "driver": card.model().driver(), "id": format!("card{index}"), "netdev": net,
            });
            if let Some(mac) = card.mac() {
                device["mac"] = json!(mac);
            }
            match card.boot() {
                Some(turn) => device["bootindex"] = json!(turn),
                None => device["romfile"] = json!(""),
            }
            self.device(device, card.address());
        }
        Ok(())
    }
}
