//! The device path in a load option: the nodes that lead the firmware to
//! a file.
use super::description;
use crate::guid::Guid;

/// A device path node: type, subtype and the bytes after its 4-byte header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: u8,
    pub sub: u8,
    pub data: Vec<u8>,
}

impl Node {
    pub(super) fn is_file(&self) -> bool {
        (self.kind, self.sub) == (0x04, 0x04)
    }

    fn is_end(&self) -> bool {
        self.kind == 0x7f
    }

    /// The partition GUID of a GPT hard drive node.
    pub fn hard_drive_uuid(&self) -> Option<Guid> {
        if (self.kind, self.sub) != (0x04, 0x01) || self.data.len() != 38 || self.data[37] != 2 {
            return None;
        }
        Some(Guid::from_bytes_le(self.data[20..36].try_into().ok()?))
    }
}

/// A load option's device path, as nodes, up to its first end node.
pub fn nodes(option: &[u8]) -> Option<Vec<Node>> {
    let path_len = u16::from_le_bytes([*option.get(4)?, *option.get(5)?]) as usize;
    let description_len = (description(option)?.encode_utf16().count() + 1) * 2;
    let mut bytes = option.get(6 + description_len..6 + description_len + path_len)?;
    let mut out = Vec::new();
    while bytes.len() >= 4 {
        let len = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
        if len < 4 || len > bytes.len() {
            return None;
        }
        let node = Node {
            kind: bytes[0],
            sub: bytes[1],
            data: bytes[4..len].to_vec(),
        };
        if node.is_end() {
            return Some(out);
        }
        out.push(node);
        bytes = &bytes[len..];
    }
    None
}
