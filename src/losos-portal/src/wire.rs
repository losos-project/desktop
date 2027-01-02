//! The frames every connection carries, and the requests and replies in
//! them.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

/// The first frame of a connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum Request {
    /// A portal method: a frame with its body, in D-Bus's little-endian
    /// encoding, follows. While it runs the caller may send a `"close"`
    /// frame, which withdraws it; then a [`Reply`] comes back, and on
    /// success a frame with the reply's body. `caller` is the relay's, on
    /// its way to the portal machine: the machine that asked, if one did.
    Call {
        interface: String,
        method: String,
        signature: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caller: Option<String>,
    },
    /// A file or folder the person picked for this machine, from the host:
    /// a [`Reply`] whose `kind` is `file` or `dir`, then its bytes, a file
    /// as it is and a folder as a tar stream, in frames ended by an empty
    /// one.
    Fetch { path: String },
    /// A file the person picked for this machine to write, written back
    /// whole: its bytes follow in frames ended by an empty one, then a
    /// [`Reply`].
    Store { path: String },
    /// A file, or an empty folder, under a folder the person picked for
    /// this machine, removed because an app in the machine removed its
    /// copy: a [`Reply`] comes back.
    Remove { path: String },
    /// A picture for the Wallpaper portal, which reads it on the host:
    /// its bytes follow as for `store`, and the [`Reply`]'s `path` is where
    /// it landed.
    Upload { name: String },
    /// From the portal machine alone: the screen as the session sees it, a
    /// PNG, as for `fetch`.
    Screenshot,
    /// From the portal machine alone: something for the person to answer in
    /// their session's prompt ([`crate::asking`]). A frame with it follows.
    Question,
}

/// The answer to a [`Request`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    /// A D-Bus error's name, when `ok` is false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The reply body's signature, after a call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// `file` or `dir`, before a fetch's bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Where an upload landed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Reply {
    #[must_use]
    pub fn ok() -> Reply {
        Reply {
            ok: true,
            ..Reply::default()
        }
    }

    pub fn failed(message: impl std::fmt::Display) -> Reply {
        Reply::error("org.freedesktop.DBus.Error.Failed", message)
    }

    pub fn error(name: &str, message: impl std::fmt::Display) -> Reply {
        Reply {
            ok: false,
            error: Some(name.to_owned()),
            message: Some(message.to_string()),
            ..Reply::default()
        }
    }
}

/// A withdrawn request, sent while a call runs.
pub const CLOSE: &[u8] = b"{\"op\":\"close\"}";

/// The most one frame carries, kept whole in memory until its last byte:
/// far more than any dialog's body, and a file goes in many frames.
pub const MAX_FRAME: usize = 4 << 20;

/// Writes one frame.
///
/// # Errors
/// If `payload` is over [`MAX_FRAME`], or `out` cannot be written.
pub fn write_frame(out: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|_| payload.len() <= MAX_FRAME)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "frame too large"))?;
    out.write_all(&len.to_be_bytes())?;
    out.write_all(payload)?;
    out.flush()
}

/// Reads one frame, or `None` where the stream ended between frames.
///
/// # Errors
/// If the stream fails or ends inside a frame, or the frame is over [`MAX_FRAME`].
pub fn read_frame(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    match input.read_exact(&mut len[..1]) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    input.read_exact(&mut len[1..])?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame of {len} bytes"),
        ));
    }
    let mut payload = vec![0u8; len];
    input.read_exact(&mut payload)?;
    Ok(Some(payload))
}

/// Reads a frame that must be there.
///
/// # Errors
/// As [`read_frame`], and if the stream ended before it.
pub fn expect_frame(input: &mut impl Read) -> io::Result<Vec<u8>> {
    read_frame(input)?.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))
}

/// Writes `value` as JSON in one frame.
///
/// # Errors
/// If it cannot be JSON, or as [`write_frame`].
pub fn write_json(out: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    write_frame(out, &serde_json::to_vec(value).map_err(io::Error::other)?)
}

/// Reads the JSON in one frame.
///
/// # Errors
/// If it is not a `T`, or as [`expect_frame`].
pub fn read_json<T: for<'de> Deserialize<'de>>(input: &mut impl Read) -> io::Result<T> {
    serde_json::from_slice(&expect_frame(input)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Copies `from` into frames ended by an empty one.
///
/// # Errors
/// If `from` cannot be read or `out` written.
pub fn send_stream(out: &mut impl Write, from: &mut impl Read) -> io::Result<u64> {
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0;
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        write_frame(out, &buf[..n])?;
        total += n as u64;
    }
    write_frame(out, &[])?;
    Ok(total)
}

/// Copies frames up to the empty one into `to`.
///
/// # Errors
/// If the stream ends before the empty one, or `to` cannot be written.
pub fn receive_stream(input: &mut impl Read, to: &mut impl Write) -> io::Result<u64> {
    let mut total = 0;
    loop {
        let frame = expect_frame(input)?;
        if frame.is_empty() {
            to.flush()?;
            return Ok(total);
        }
        to.write_all(&frame)?;
        total += frame.len() as u64;
    }
}
