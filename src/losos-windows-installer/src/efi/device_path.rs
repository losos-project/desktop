//! The device path in a load option: the nodes that lead the firmware to
//! a file.
use super::{Partition, description, ucs2};
use crate::guid::Guid;

/// A device path node: type, subtype and the bytes after its 4-byte header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: u8,
    pub sub: u8,
    pub data: Vec<u8>,
}

impl Node {
    /// The hard drive node of a GPT partition.
    pub(super) fn hard_drive(partition: &Partition) -> Self {
        let mut data = Vec::new();
        data.extend_from_slice(&partition.number.to_le_bytes());
        data.extend_from_slice(&partition.start_lba.to_le_bytes());
        data.extend_from_slice(&partition.size_lba.to_le_bytes());
        data.extend_from_slice(&partition.uuid.to_bytes_le());
        // Partition format 2: GPT; signature type 2: a GUID.
        data.extend_from_slice(&[0x02, 0x02]);
        Node {
            kind: 0x04,
            sub: 0x01,
            data,
        }
    }

    /// The file path node that names `path`.
    pub(super) fn file(path: &str) -> Self {
        Node {
            kind: 0x04,
            sub: 0x04,
            data: ucs2(path),
        }
    }

    /// The end of the whole device path.
    pub(super) fn end() -> Self {
        Node {
            kind: 0x7f,
            sub: 0xff,
            data: Vec::new(),
        }
    }

    /// Adds the node to `out`: its type, its length and its bytes. `None`
    /// when they are more than the 16-bit length can count.
    pub(super) fn write_to(&self, out: &mut Vec<u8>) -> Option<()> {
        let len = u16::try_from(4 + self.data.len()).ok()?;
        out.extend_from_slice(&[self.kind, self.sub]);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&self.data);
        Some(())
    }

    pub(super) fn is_file(&self) -> bool {
        (self.kind, self.sub) == (0x04, 0x04)
    }

    fn is_end(&self) -> bool {
        self.kind == 0x7f
    }

    /// The partition GUID of a GPT hard drive node.
    #[must_use]
    pub fn hard_drive_uuid(&self) -> Option<Guid> {
        if (self.kind, self.sub) != (0x04, 0x01) || self.data.len() != 38 || self.data[37] != 2 {
            return None;
        }
        Some(Guid::from_bytes_le(self.data[20..36].try_into().ok()?))
    }
}

/// A load option's device path, as nodes, up to its first end node.
#[must_use]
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
