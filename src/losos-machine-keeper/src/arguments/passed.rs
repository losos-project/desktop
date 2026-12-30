//! What a machine has of the computer's: devices, folders and memory. Its TPM
//! is a program of the computer's too.

use serde_json::json;

use super::{Access, Arguments, Given};
use crate::definition::Definition;

impl Arguments {
    pub(super) fn passed(&mut self, machine: &Definition, given: &Given) {
        let devices = machine.devices();
        for (index, pci) in devices.pci().iter().enumerate() {
            self.device(
                json!({ "driver": "vfio-pci", "id": format!("pci{index}"), "host": pci.address() }),
                pci.place(),
            );
        }
        for (index, node) in given.usb.iter().enumerate() {
            let node = self.file(node, Access::Write);
            self.device(
                json!({
                    "driver": "usb-host", "id": format!("usb{index}"), "bus": "usb.0",
                    "hostdevice": node,
                }),
                None,
            );
        }
        for (index, folder) in devices.folders().iter().enumerate() {
            let rights = if folder.read_only() {
                "security_model=none,readonly=on"
            } else {
                "security_model=mapped-xattr"
            };
            // The way through its own open files: the unit sees no home.
            let number = self.number(folder.path(), Access::Folder);
            let path = format!("/proc/self/fd/{number}");
            self.say(&[
                "-fsdev",
                &format!("local,id=folder{index},path={path},{rights}"),
            ]);
            self.device(
                json!({
                    "driver": "virtio-9p-pci", "fsdev": format!("folder{index}"),
                    "mount_tag": folder.tag(),
                }),
                None,
            );
        }
        if let Some((name, size)) = devices.shared() {
            self.json(
                "-object",
                &json!({
                    "qom-type": "memory-backend-file", "id": "shared", "share": true,
                    "mem-path": format!("/dev/shm/{name}"), "size": size << 20,
                }),
            );
            self.device(
                json!({ "driver": "ivshmem-plain", "id": "shmem", "memdev": "shared" }),
                machine.place("shmem"),
            );
        }
        if let Some(socket) = &given.tpm {
            let number = self.number(socket, Access::Socket);
            self.say(&[
                "-chardev",
                &format!("socket,id=tpm,fd={number}"),
                "-tpmdev",
                "emulator,id=tpm0,chardev=tpm",
            ]);
            self.json("-device", &json!({ "driver": "tpm-crb", "tpmdev": "tpm0" }));
        }
    }
}
