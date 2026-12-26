//! The frames the host and a machine say to each other about security keys
//! and served localhost ports.

use crate::REPORT_LEN;

/// One frame between the host and a machine on [`KEYS_PORT`]: a kind, the
/// key it is about, and what it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// The host has key `key`; the machine makes a copy of it.
    Add {
        key: u8,
        vendor: u32,
        product: u32,
        name: String,
    },
    /// Key `key` is gone.
    Remove { key: u8 },
    /// One CTAPHID report: from the key to the machine, or from the machine
    /// to the key.
    Report { key: u8, report: [u8; REPORT_LEN] },
    /// From a machine: a program there listens on localhost `port`, which
    /// the host forwards its own localhost `port` to.
    Serves { port: u16 },
    /// From a machine: nothing there listens on `port` any more.
    Stopped { port: u16 },
}

const ADD: u8 = 1;
const REMOVE: u8 = 2;
const REPORT: u8 = 3;
const SERVES: u8 = 4;
const STOPPED: u8 = 5;
/// The longest key name a frame carries, which is uhid's limit too.
const NAME_MAX: usize = 127;

impl Frame {
    /// The frame as bytes: kind, key, payload length (two bytes, little
    /// endian), payload.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let (kind, key, payload) = match self {
            Frame::Add {
                key,
                vendor,
                product,
                name,
            } => {
                let mut payload = Vec::with_capacity(8 + name.len());
                payload.extend_from_slice(&vendor.to_le_bytes());
                payload.extend_from_slice(&product.to_le_bytes());
                payload.extend_from_slice(truncate(name, NAME_MAX).as_bytes());
                (ADD, *key, payload)
            }
            Frame::Remove { key } => (REMOVE, *key, Vec::new()),
            Frame::Report { key, report } => (REPORT, *key, report.to_vec()),
            Frame::Serves { port } => (SERVES, 0, port.to_le_bytes().to_vec()),
            Frame::Stopped { port } => (STOPPED, 0, port.to_le_bytes().to_vec()),
        };
        // 135 bytes at most, a key with the longest name.
        let length = u16::try_from(payload.len()).unwrap_or(u16::MAX);
        let mut bytes = Vec::with_capacity(4 + payload.len());
        bytes.push(kind);
        bytes.push(key);
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(&payload);
        bytes
    }

    /// Reads one frame, or `None` at the end of the stream.
    ///
    /// # Errors
    /// When the stream fails, or for a frame this does not understand, which
    /// ends the connection: both ends come from the same image.
    pub fn read(from: &mut impl std::io::Read) -> std::io::Result<Option<Frame>> {
        let mut head = [0u8; 4];
        match from.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let len = u16::from_le_bytes([head[2], head[3]]) as usize;
        let mut payload = vec![0u8; len];
        from.read_exact(&mut payload)?;
        Frame::decode(head[0], head[1], &payload)
            .map(Some)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "bad frame"))
    }

    fn decode(kind: u8, key: u8, payload: &[u8]) -> Option<Frame> {
        match kind {
            ADD if payload.len() >= 8 => Some(Frame::Add {
                key,
                vendor: u32::from_le_bytes(payload[0..4].try_into().ok()?),
                product: u32::from_le_bytes(payload[4..8].try_into().ok()?),
                name: String::from_utf8_lossy(&payload[8..payload.len().min(8 + NAME_MAX)])
                    .into_owned(),
            }),
            REMOVE if payload.is_empty() => Some(Frame::Remove { key }),
            REPORT => Some(Frame::Report {
                key,
                report: payload.try_into().ok()?,
            }),
            SERVES => Some(Frame::Serves {
                port: u16::from_le_bytes(payload.try_into().ok()?),
            }),
            STOPPED => Some(Frame::Stopped {
                port: u16::from_le_bytes(payload.try_into().ok()?),
            }),
            _ => None,
        }
    }
}

pub(super) fn truncate(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
