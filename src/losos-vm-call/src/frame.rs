//! Frames, and the arguments that the first of a call carries.

use std::io::{self, Read, Write};

/// The caller's arguments, each ended by a NUL. Always the first frame.
pub const ARGS: u8 = b'A';
/// A piece of the caller's standard input.
pub const STDIN: u8 = b'I';
/// The caller's standard input ended. Nothing follows from the caller; the
/// connection stays open until the command exits, and closing it early
/// stops the command.
pub const STDIN_END: u8 = b'E';
/// A piece of the command's standard output.
pub const STDOUT: u8 = b'O';
/// A piece of the command's standard error.
pub const STDERR: u8 = b'R';
/// The command exited: its status as a big-endian `i32`, 128 plus the
/// signal's number if a signal ended it, as a shell reports it. The last
/// frame.
pub const EXIT: u8 = b'X';

/// The most one frame carries. Arguments are a few hundred bytes, and pipe
/// reads come in pieces of 64 KiB at most.
pub const MAX_FRAME: u32 = 1 << 20;

/// Writes one frame.
///
/// # Errors
/// If the payload is over [`MAX_FRAME`], or `out` cannot be written.
pub fn write_frame(out: &mut impl Write, tag: u8, payload: &[u8]) -> io::Result<()> {
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|len| *len <= MAX_FRAME)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "frame too large"))?;
    let mut head = [0u8; 5];
    head[0] = tag;
    head[1..].copy_from_slice(&len.to_be_bytes());
    out.write_all(&head)?;
    out.write_all(payload)?;
    out.flush()
}

/// Reads one frame, or `None` where the stream ended between frames.
///
/// # Errors
/// If the stream fails or ends inside a frame, or the frame is over [`MAX_FRAME`].
pub fn read_frame(input: &mut impl Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut head = [0u8; 5];
    match input.read_exact(&mut head[..1]) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    input.read_exact(&mut head[1..])?;
    let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]);
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame of {len} bytes"),
        ));
    }
    let mut payload = vec![0u8; len as usize];
    input.read_exact(&mut payload)?;
    Ok(Some((head[0], payload)))
}

/// The payload of an [`ARGS`] frame.
pub fn encode_args<S: AsRef<str>>(args: &[S]) -> Vec<u8> {
    let mut out = Vec::new();
    for arg in args {
        out.extend_from_slice(arg.as_ref().as_bytes());
        out.push(0);
    }
    out
}

/// The arguments in an [`ARGS`] frame. An argument cannot hold a NUL, so none is lost.
///
/// # Errors
/// If the last argument has no NUL, or one is not UTF-8, since a command line
/// built from it would not be the one the caller wrote.
pub fn decode_args(payload: &[u8]) -> io::Result<Vec<String>> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = payload.strip_suffix(&[0]) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "arguments not NUL-ended",
        ));
    };
    body.split(|b| *b == 0)
        .map(|arg| {
            String::from_utf8(arg.to_vec())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "argument not UTF-8"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let mut wire = Vec::new();
        write_frame(&mut wire, ARGS, &encode_args(&["-t", "device", ""])).unwrap();
        write_frame(&mut wire, STDIN_END, &[]).unwrap();
        let mut input = wire.as_slice();
        let (tag, payload) = read_frame(&mut input).unwrap().unwrap();
        assert_eq!(tag, ARGS);
        assert_eq!(decode_args(&payload).unwrap(), ["-t", "device", ""]);
        assert_eq!(read_frame(&mut input).unwrap(), Some((STDIN_END, vec![])));
        assert_eq!(read_frame(&mut input).unwrap(), None);
    }

    #[test]
    fn no_arguments() {
        assert_eq!(decode_args(&encode_args::<&str>(&[])).unwrap(), [""; 0]);
    }

    #[test]
    fn refuses_bad_frames() {
        let mut huge = vec![STDOUT];
        huge.extend_from_slice(&(MAX_FRAME + 1).to_be_bytes());
        assert!(read_frame(&mut huge.as_slice()).is_err());
        // Cut off inside a frame is an error, not the end.
        assert!(read_frame(&mut [STDOUT, 0, 0].as_slice()).is_err());
        assert!(decode_args(b"no-nul").is_err());
        assert!(decode_args(&[0xff, 0]).is_err());
    }
}
