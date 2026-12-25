//! The disks: encryption, and the verified system image.

use super::{attr, Context};
use crate::attr::{Attr, AttrResult};

/// Whether any block device is a LUKS mapping.
///
/// device-mapper writes the mapping's UUID as `CRYPT-LUKS2-<uuid>-<name>`, so
/// the prefix is the check. Reading it from sysfs rather than shelling out to
/// cryptsetup keeps this working in an initrd and inside a test fixture.
pub(super) fn disk_encryption(ctx: &Context) -> Attr {
    let mut encrypted = Vec::new();
    for device in ctx.entries("/sys/block") {
        let uuid = ctx.read(&format!("/sys/block/{device}/dm/uuid"));
        if let Some(uuid) = uuid {
            if uuid.starts_with("CRYPT-LUKS") {
                let name = ctx
                    .read(&format!("/sys/block/{device}/dm/name"))
                    .unwrap_or_else(|| device.clone());
                encrypted.push(name);
            }
        }
    }

    let found = !encrypted.is_empty();
    attr(
        "DiskEncryption",
        "Disk encryption",
        "Personal files are stored on an encrypted volume, so removing the \
         drive does not reveal them.",
        if found { AttrResult::Encrypted } else { AttrResult::NotEncrypted },
        1,
        found,
        if found {
            format!("/sys/block/*/dm/uuid: LUKS mapping(s) {}", encrypted.join(", "))
        } else {
            "/sys/block/*/dm/uuid: no CRYPT-LUKS mapping".to_string()
        },
    )
}

/// dm-verity on /usr: the OS image is verified block by block as it is read.
pub(super) fn verity_usr(ctx: &Context) -> Attr {
    let mut verity = Vec::new();
    for device in ctx.entries("/sys/block") {
        if let Some(uuid) = ctx.read(&format!("/sys/block/{device}/dm/uuid")) {
            if uuid.starts_with("CRYPT-VERITY") {
                verity.push(device);
            }
        }
    }

    let found = !verity.is_empty();
    attr(
        "VerityUsr",
        "Verified system image",
        "The operating system's files are checked against a signed hash tree \
         every time they are read, so a modified system file cannot go \
         unnoticed.",
        if found { AttrResult::Valid } else { AttrResult::NotValid },
        3,
        found,
        if found {
            format!("/sys/block/*/dm/uuid: verity target(s) {}", verity.join(", "))
        } else {
            "/sys/block/*/dm/uuid: no CRYPT-VERITY mapping".to_string()
        },
    )
}
