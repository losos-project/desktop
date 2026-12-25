//! A message from the bytes that came off the wire.

use std::io;

use serde::de::DeserializeOwned;

use super::{kind, Message};
use crate::{FileData, Video};

impl Message {
    /// A message from its type byte and payload.
    ///
    /// # Errors
    /// If there is no such type, or the payload is not one of that type.
    pub fn decode(kind: u8, body: &[u8]) -> io::Result<Message> {
        fn json<T: DeserializeOwned>(body: &[u8]) -> io::Result<T> {
            serde_json::from_slice(body).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        }
        Ok(match kind {
            kind::HELLO => Message::Hello(json(body)?),
            kind::WELCOME => Message::Welcome(json(body)?),
            kind::ERROR => Message::Error(json(body)?),
            kind::LIST_APPS => Message::ListApps,
            kind::APPS => Message::Apps(json(body)?),
            kind::LAUNCH => Message::Launch(json(body)?),
            kind::WATCH => Message::Watch,
            kind::WINDOW_OPENED => Message::WindowOpened(json(body)?),
            kind::WINDOW_CHANGED => Message::WindowChanged(json(body)?),
            kind::WINDOW_CLOSED => Message::WindowClosed(json(body)?),
            kind::VIDEO => Message::Video(video(body).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "short video message")
            })?),
            kind::POINTER => Message::Pointer(json(body)?),
            kind::BUTTON => Message::Button(json(body)?),
            kind::SCROLL => Message::Scroll(json(body)?),
            kind::KEY => Message::Key(json(body)?),
            kind::TEXT => Message::Text(json(body)?),
            kind::RESIZE => Message::Resize(json(body)?),
            kind::CLOSE => Message::Close(json(body)?),
            kind::FOCUS => Message::Focus(json(body)?),
            kind::KEYFRAME => Message::Keyframe(json(body)?),
            kind::MENUS => Message::Menus(json(body)?),
            kind::ACTIVATE_MENU => Message::ActivateMenu(json(body)?),
            kind::CLIPBOARD => Message::Clipboard(json(body)?),
            kind::FILE_START => Message::FileStart(json(body)?),
            kind::FILE_DATA => {
                Message::FileData(file_data(body).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "short file message")
                })?)
            }
            kind::FILE_END => Message::FileEnd(json(body)?),
            kind::FILE_SAVED => Message::FileSaved(json(body)?),
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown message type {other:#04x}"),
                ))
            }
        })
    }
}

/// A picture: its numbers, then its video data. None if the numbers are cut
/// short.
fn video(body: &[u8]) -> Option<Video> {
    let (window, rest) = body.split_first_chunk()?;
    let (width, rest) = rest.split_first_chunk()?;
    let (height, rest) = rest.split_first_chunk()?;
    let (flags, rest) = rest.split_first()?;
    let (micros, data) = rest.split_first_chunk()?;
    Some(Video {
        window: u32::from_le_bytes(*window),
        width: u32::from_le_bytes(*width),
        height: u32::from_le_bytes(*height),
        keyframe: flags & 1 != 0,
        micros: u64::from_le_bytes(*micros),
        data: data.to_vec(),
    })
}

/// A piece of a file, after the file's number.
fn file_data(body: &[u8]) -> Option<FileData> {
    let (file, data) = body.split_first_chunk()?;
    Some(FileData {
        file: u32::from_le_bytes(*file),
        data: data.to_vec(),
    })
}
