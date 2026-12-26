//! Writing messages to a stream, and reading them back off it.

use std::io::{self, Read, Write};

use crate::{Message, MAX_MESSAGE};

/// Writes one message.
///
/// # Errors
/// If `w` cannot be written.
pub fn write(w: &mut impl Write, message: &Message) -> io::Result<()> {
    w.write_all(&message.encode())
}

/// Reads one message.
///
/// # Errors
/// At the end of the stream, and as [`read_up_to`] of [`MAX_MESSAGE`].
pub fn read(r: &mut impl Read) -> io::Result<Message> {
    read_up_to(r, MAX_MESSAGE)
}

/// Reads one message of at most `limit` bytes: a small limit for whoever has
/// not proved who they are, not the 64 MiB a video frame may take.
///
/// # Errors
/// If it is longer, before anything is allocated for it, or is no message.
pub fn read_up_to(r: &mut impl Read, limit: usize) -> io::Result<Message> {
    let mut length = [0; 4];
    r.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 || length > limit.min(MAX_MESSAGE) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("message of {length} bytes"),
        ));
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body)?;
    Message::decode(body[0], &body[1..])
}
