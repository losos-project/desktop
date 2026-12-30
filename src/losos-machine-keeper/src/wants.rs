//! What a definition wants of the computer. This decides whether a person is
//! asked for their password, so what is not named here must be harmless.

use std::collections::BTreeSet;

use crate::{
    arguments::Access,
    definition::{Card, Definition, Firmware, Place, Screen, Trait},
};

/// What a definition wants of the computer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Wants {
    given: BTreeSet<String>,
    reserved: BTreeSet<String>,
}

impl Wants {
    /// The computer's disks, files, folders and devices, as a person is told
    /// of them. Who gives a machine one of these gives it what root guards.
    #[must_use]
    pub fn given(&self) -> &BTreeSet<String> {
        &self.given
    }

    /// What is the OS's own to say of a machine.
    #[must_use]
    pub fn reserved(&self) -> &BTreeSet<String> {
        &self.reserved
    }
}

impl Wants {
    /// Where libvirt kept the machines' firmware variables.
    #[must_use]
    pub const fn variables() -> &'static str {
        "/var/lib/libvirt/qemu/nvram/"
    }

    /// What `machine` wants.
    #[must_use]
    pub fn of(machine: &Definition) -> Wants {
        let mut wants = Wants::default();
        wants.devices(machine);
        let devices = machine.devices();
        match machine.board().firmware() {
            Firmware::Kernel { kernel, initrd, .. } => {
                for file in initrd.iter().chain([kernel]) {
                    wants.given.insert(format!("the file {file}"));
                }
            }
            Firmware::Uefi {
                variables: Some(variables),
                ..
            } if !Wants::is_own_variables(variables) => {
                wants.given.insert(format!("the file {variables}"));
            }
            Firmware::Uefi { .. } | Firmware::Bios => {}
        }
        if let Screen::Card { node } = devices.screen()
            && !Wants::is_render_node(node)
        {
            wants.given.insert(format!("the device {node}"));
        }
        if machine.board().is(Trait::HostIdentity) {
            // Its serial numbers are root's to read.
            wants.given.insert("the PC's serial numbers".to_owned());
        }
        if machine.service() {
            wants.reserved.insert("to be a part of LosOS".to_owned());
        }
        if let Some((Some(cid), _)) = devices.vsock() {
            wants.reserved.insert(format!("the address {cid}"));
        }
        if machine.is_locked() {
            wants.reserved.insert("an encrypted disk".to_owned());
        }
        wants
    }

    fn devices(&mut self, machine: &Definition) {
        let devices = machine.devices();
        let given = &mut self.given;
        for disk in devices.disks() {
            let under = disk.backing().iter().map(|layer| (layer.place(), true));
            let disk = disk
                .place()
                .into_iter()
                .map(|place| (place, disk.access() == Access::Read));
            for (place, only_read) in disk.chain(under) {
                let rights = Wants::rights(only_read);
                match place {
                    Place::Volume(_) => {}
                    Place::File(path) => drop(given.insert(format!("the file {path}{rights}"))),
                    Place::Block(path) => drop(given.insert(format!("the disk {path}{rights}"))),
                }
            }
        }
        for folder in devices.folders() {
            let rights = Wants::rights(folder.read_only());
            given.insert(format!("the folder {}{rights}", folder.path()));
        }
        for card in devices
            .cards()
            .iter()
            .filter(|card| card.bridge() != Card::default_bridge())
        {
            given.insert(format!("the network {}", card.bridge()));
        }
        for pci in devices.pci() {
            given.insert(format!("the device {}", pci.address()));
        }
        for usb in devices.usb() {
            let (vendor, product) = usb.kind();
            given.insert(format!("the USB device {vendor:04x}:{product:04x}"));
        }
        for input in devices.evdev() {
            given.insert(format!("the keyboard or mouse {}", input.path()));
        }
        if let Some((name, _)) = devices.shared() {
            given.insert(format!("the memory /dev/shm/{name}"));
        }
    }

    fn rights(only_read: bool) -> &'static str {
        if only_read { " (to read)" } else { "" }
    }

    /// What a person is told a machine gets that it did not have before.
    #[must_use]
    pub fn beyond<'a>(&'a self, before: &'a Wants) -> Vec<&'a str> {
        self.given
            .difference(&before.given)
            .map(String::as_str)
            .collect()
    }

    /// Whether this is a file among the machines' variables.
    #[must_use]
    pub fn is_own_variables(path: &str) -> bool {
        path.strip_prefix(Wants::variables())
            .is_some_and(|name| !name.is_empty() && !name.starts_with('.') && !name.contains('/'))
    }

    /// Whether this is what programs draw with on a graphics card: it shows
    /// nobody's screen.
    fn is_render_node(path: &str) -> bool {
        path.strip_prefix("/dev/dri/renderD")
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
    }
}
