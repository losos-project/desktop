//! The firmware boot entry for Limine.
//!
//! An image of LosOS's own boots without one, from the removable-media path
//! `\EFI\BOOT\BOOTX64.EFI` (limine.nix). On a Windows disk that path is
//! Windows' own fallback, so Limine goes beside it at
//! `\EFI\losos\grubx64.efi` (shim's second-stage name; the file is Limine),
//! and the firmware is told about it the way efibootmgr tells it: a
//! `Boot####` variable holding an `EFI_LOAD_OPTION`, first in `BootOrder`.
//! Limine's menu then lists Windows Boot Manager beside LosOS by itself.
//!
//! This module only builds and reads the bytes (UEFI 2.10, 3.1.3 and 10.3);
//! windows/firmware.rs reads and writes the variables.
use crate::guid::Guid;

mod device_path;
#[cfg(test)]
mod tests;

pub use device_path::{Node, nodes};

/// `EFI_GLOBAL_VARIABLE`, the namespace of `Boot####` and `BootOrder`.
pub const GLOBAL_VARIABLE: &str = "{8BE4DF61-93CA-11D2-AA0D-00E098032B8C}";
/// Non-volatile, boot service and runtime access.
pub const ATTRIBUTES: u32 = 0x7;
const LOAD_OPTION_ACTIVE: u32 = 0x1;

/// The ESP, as a hard drive media device path names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partition {
    /// The GPT entry's 1-based index.
    pub number: u32,
    pub start_lba: u64,
    pub size_lba: u64,
    pub uuid: Guid,
}

/// `text` as the firmware stores it: UTF-16, ended by a zero.
fn ucs2(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// An `EFI_LOAD_OPTION` that starts `path` on `partition`, shown in the
/// firmware's menu as `description`, or `None` when it is too long for one.
#[must_use]
pub fn load_option(description: &str, partition: &Partition, path: &str) -> Option<Vec<u8>> {
    encode_option(
        description,
        &[Node::hard_drive(partition), Node::file(path)],
    )
}

/// The load option shown as `description` that follows `path`.
fn encode_option(description: &str, path: &[Node]) -> Option<Vec<u8>> {
    let mut device_path = Vec::new();
    for node in path.iter().chain([&Node::end()]) {
        node.write_to(&mut device_path)?;
    }
    let path_len = u16::try_from(device_path.len()).ok()?;
    let mut option = Vec::new();
    option.extend_from_slice(&LOAD_OPTION_ACTIVE.to_le_bytes());
    option.extend_from_slice(&path_len.to_le_bytes());
    option.extend_from_slice(&ucs2(description));
    option.extend_from_slice(&device_path);
    Some(option)
}

/// A load option's description, if it is a well-formed one.
#[must_use]
pub fn description(option: &[u8]) -> Option<String> {
    let text = option.get(6..)?;
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16(&units).ok()
}

/// The file path of a load option's first file path node, if it has one.
pub fn file_path(option: &[u8]) -> Option<String> {
    let node = nodes(option)?.into_iter().find(Node::is_file)?;
    let units: Vec<u16> = node
        .data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16(&units).ok()
}

/// Windows Boot Manager's own load option with its file swapped for
/// `path`: everything that leads the firmware to the ESP is kept exactly as
/// Windows registered it, which is the form this firmware is known to boot.
/// None if `option` does not name a file on a GPT partition that is `esp`.
#[must_use]
pub fn beside(option: &[u8], esp: Guid, description: &str, path: &str) -> Option<Vec<u8>> {
    let mut nodes = nodes(option)?;
    let file = nodes.iter().position(Node::is_file)?;
    nodes.truncate(file);
    if !nodes.iter().any(|n| n.hard_drive_uuid() == Some(esp)) {
        return None;
    }
    nodes.push(Node::file(path));
    encode_option(description, &nodes)
}

#[must_use]
pub fn boot_variable(number: u16) -> String {
    format!("Boot{number:04X}")
}

#[must_use]
pub fn parse_order(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

#[must_use]
pub fn encode_order(order: &[u16]) -> Vec<u8> {
    order.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// `order` with `first` moved, or added, to the front.
#[must_use]
pub fn with_first(order: &[u16], first: u16) -> Vec<u16> {
    std::iter::once(first)
        .chain(order.iter().copied().filter(|&n| n != first))
        .collect()
}
