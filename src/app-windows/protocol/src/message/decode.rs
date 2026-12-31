//! A message from the bytes that came off the wire.

use std::io;

use serde::de::DeserializeOwned;

use super::{kind::Kind, Message};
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
        let kind = Kind::of(kind).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unknown message type {kind:#04x}"),
            )
        })?;
        Ok(match kind {
            Kind::Hello => Message::Hello(json(body)?),
            Kind::Welcome => Message::Welcome(json(body)?),
            Kind::Error => Message::Error(json(body)?),
            Kind::ListApps => Message::ListApps,
            Kind::Apps => Message::Apps(json(body)?),
            Kind::Launch => Message::Launch(json(body)?),
            Kind::Watch => Message::Watch,
            Kind::WindowOpened => Message::WindowOpened(json(body)?),
            Kind::WindowChanged => Message::WindowChanged(json(body)?),
            Kind::WindowClosed => Message::WindowClosed(json(body)?),
            Kind::Video => Message::Video(video(body).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "short video message")
            })?),
            Kind::Pointer => Message::Pointer(json(body)?),
            Kind::Button => Message::Button(json(body)?),
            Kind::Scroll => Message::Scroll(json(body)?),
            Kind::Key => Message::Key(json(body)?),
            Kind::Text => Message::Text(json(body)?),
            Kind::Resize => Message::Resize(json(body)?),
            Kind::Close => Message::Close(json(body)?),
            Kind::Focus => Message::Focus(json(body)?),
            Kind::Keyframe => Message::Keyframe(json(body)?),
            Kind::Menus => Message::Menus(json(body)?),
            Kind::ActivateMenu => Message::ActivateMenu(json(body)?),
            Kind::Clipboard => Message::Clipboard(json(body)?),
            Kind::FileStart => Message::FileStart(json(body)?),
            Kind::FileData => {
                Message::FileData(file_data(body).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "short file message")
                })?)
            }
            Kind::FileEnd => Message::FileEnd(json(body)?),
            Kind::FileSaved => Message::FileSaved(json(body)?),
            Kind::Files => Message::Files,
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
