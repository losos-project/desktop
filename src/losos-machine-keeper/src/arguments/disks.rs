//! Disks and CDs.

use serde_json::{Value, json};

use super::{Access, Arguments};
use crate::definition::{Bus, Definition, Disk, Image, Place, Trait};

impl Arguments {
    pub(super) fn disks(&mut self, machine: &Definition) {
        let disks = machine.devices().disks();
        if disks.iter().any(|disk| disk.bus() == Bus::Scsi) {
            self.device(
                json!({ "driver": "virtio-scsi-pci", "id": "scsi" }),
                machine.devices().scsi(),
            );
        }
        let turns = machine.turns();
        for (index, (disk, turn)) in disks.iter().zip(turns).enumerate() {
            let node = disk.place().map(|place| self.node(index, disk, place));
            self.drive(index, disk, node, turn);
        }
    }

    /// The disk's file, over the layers under it, by QEMU's name for them.
    fn node(&mut self, index: usize, disk: &Disk, place: &Place) -> String {
        // From the bottom up. Each is told what is under it, and the lowest
        // that nothing is, so QEMU goes by nothing an image says itself.
        let mut under = Value::Null;
        for (depth, layer) in disk.backing().iter().enumerate().rev() {
            let name = format!("disk{index}-under{depth}");
            let file = self.file(&layer.place().path(), Access::Read);
            let mut node = json!({
                "driver": layer.image().name(), "node-name": name, "read-only": true,
                "file": {
                    "driver": Arguments::protocol(layer.place()), "filename": file,
                    "read-only": true,
                },
            });
            if layer.image() == Image::Qcow2 {
                node["backing"] = under;
            }
            self.json("-blockdev", &node);
            under = json!(name);
        }
        let file = self.file(&place.path(), disk.access());
        let read_only = disk.access() == Access::Read;
        let direct = disk.access() == Access::Direct;
        let name = format!("disk{index}");
        let discard = if disk.discard() { "unmap" } else { "ignore" };
        let mut node = json!({
            "driver": disk.image().name(), "node-name": name, "read-only": read_only,
            "discard": discard, "cache": { "direct": direct },
            "file": {
                "driver": Arguments::protocol(place), "filename": file,
                "read-only": read_only, "discard": discard,
                "cache": { "direct": direct },
                "aio": if direct { "native" } else { "threads" },
            },
        });
        if disk.image() == Image::Qcow2 {
            node["backing"] = under;
            if disk.encrypted() {
                node["encrypt"] = json!({ "format": "luks", "key-secret": "key" });
            }
        }
        self.json("-blockdev", &node);
        name
    }

    /// What reads a file, or a disk of the computer's.
    fn protocol(place: &Place) -> &'static str {
        match place {
            Place::Block(_) => "host_device",
            Place::Volume(_) | Place::File(_) => "file",
        }
    }

    /// The drive the machine sees.
    fn drive(&mut self, index: usize, disk: &Disk, node: Option<String>, turn: Option<u32>) {
        let mut drive = json!({ "id": format!("drive{index}") });
        if let Some(node) = node {
            drive["drive"] = json!(node);
        }
        if let Some(turn) = turn {
            drive["bootindex"] = json!(turn);
        }
        if let Some(serial) = disk.serial() {
            drive["serial"] = json!(serial);
        }
        let kind = |cd: &'static str, disk_: &'static str| if disk.cd() { cd } else { disk_ };
        match disk.bus() {
            Bus::Virtio => drive["driver"] = json!("virtio-blk-pci"),
            Bus::Sata if self.express => {
                drive["driver"] = json!(kind("ide-cd", "ide-hd"));
                drive["bus"] = json!(format!("ide.{}", disk.unit()));
            }
            Bus::Sata => {
                drive["driver"] = json!(kind("ide-cd", "ide-hd"));
                drive["bus"] = json!(format!("ide.{}", disk.unit() / 2));
                drive["unit"] = json!(disk.unit() % 2);
            }
            Bus::Scsi => {
                drive["driver"] = json!(kind("scsi-cd", "scsi-hd"));
                drive["bus"] = json!("scsi.0");
            }
            Bus::Usb => {
                drive["driver"] = json!("usb-storage");
                drive["bus"] = json!("usb.0");
            }
        }
        // Only a virtio disk is a PCI device of its own.
        let address = disk.address().filter(|_| disk.bus() == Bus::Virtio);
        self.device(drive, address);
    }
}

impl Definition {
    /// Each disk's turn to be started from. A definition that gives no device
    /// one says which kind goes first, the disk when it says nothing.
    fn turns(&self) -> Vec<Option<u32>> {
        let disks = &self.devices().disks();
        let written = disks.iter().any(|disk| disk.boot().is_some())
            || self
                .devices()
                .cards()
                .iter()
                .any(|card| card.boot().is_some());
        if written {
            return disks.iter().map(Disk::boot).collect();
        }
        let first = |cd: bool| disks.iter().position(|disk| disk.cd() == cd);
        let (cd, disk) = (first(true), first(false));
        let (one, two) = if self.board().is(Trait::CdFirst) {
            (cd, disk)
        } else {
            (disk, cd)
        };
        (0..disks.len())
            .map(|index| match Some(index) {
                turn if turn == one => Some(1),
                turn if turn == two => Some(2),
                _ => None,
            })
            .collect()
    }
}
