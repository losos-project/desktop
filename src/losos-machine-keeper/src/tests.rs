//! Definitions as libvirt left them, and what QEMU is told of them.

mod arguments;
mod carrying;
mod keeping;

use crate::{
    arguments::{Arguments, Given},
    definition::{Definition, Extra},
};

/// Definitions as libvirt wrote them down.
enum Kept {}

impl Kept {
    const WINDOWS: &'static str = include_str!("tests/win.xml");
    const GAMING: &'static str = include_str!("tests/gaming-lg.xml");
    const MONITOR: &'static str = include_str!("tests/gaming-monitor.xml");
    const GPU: &'static str = include_str!("tests/gpu.xml");
    const BIOS: &'static str = include_str!("tests/bios.xml");

    fn all() -> [&'static str; 5] {
        [
            Kept::WINDOWS,
            Kept::GAMING,
            Kept::MONITOR,
            Kept::GPU,
            Kept::BIOS,
        ]
    }

    /// What a machine of a computer with KVM is given.
    fn given(machine: &Definition) -> Given {
        Given {
            kvm: true,
            folder: "/run/losos-vm/test".to_owned(),
            screen: "/run/losos-machine-screens/test".to_owned(),
            firmware: Some(("/fw/code.fd".to_owned(), "/fw/vars.fd".to_owned())),
            cid: machine.devices.vsock.is_some().then_some(70000),
            ports: vec!["vnet-test".to_owned(); machine.devices.cards.len()],
            usb: Vec::new(),
            tpm: machine
                .devices
                .has(Extra::Tpm)
                .then(|| "/run/tpm.sock".to_owned()),
            key: None,
            identity: Vec::new(),
        }
    }

    fn arguments(xml: &str) -> Arguments {
        let machine = Definition::read(xml).unwrap();
        Arguments::of(&machine, &Kept::given(&machine)).unwrap()
    }
}
