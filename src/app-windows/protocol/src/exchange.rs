//! What the two ends hand each other: the clipboard's text, and files.

use serde::{Deserialize, Serialize};

/// The clipboard's text, sent by either end when its own changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clipboard {
    pub text: String,
}

/// Host: a file for the guest, such as an installer downloaded here, whose
/// bytes follow in [`Message::FileData`](crate::Message::FileData) pieces and then
/// [`Message::FileEnd`](crate::Message::FileEnd). The guest keeps it in its own downloads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileStart {
    /// The host's number for it, which the pieces and the answer carry.
    pub file: u32,
    /// Its name without a folder, which the guest may change to keep it
    /// from replacing another file.
    pub name: String,
    pub size: u64,
    /// Whether the guest should open it once it is all there, as a double
    /// click would: a disk image mounts, an installer package starts.
    pub open: bool,
}

/// The next piece of a file, at most [`FILE_PIECE`] bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct FileData {
    pub file: u32,
    pub data: Vec<u8>,
}

/// Guest: a file is all there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileSaved {
    pub file: u32,
    /// Where it is on the guest.
    pub path: String,
    /// Whether it was opened as asked; an [`Message::Error`](crate::Message::Error) says why not.
    pub opened: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileRef {
    pub file: u32,
}

/// How much of a file one [`Message::FileData`](crate::Message::FileData) carries.
pub const FILE_PIECE: usize = 1 << 20;
