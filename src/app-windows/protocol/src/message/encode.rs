//! A message as the bytes that go on the wire.

use serde::Serialize;

use super::{kind::Kind, Message, VIDEO_HEADER};

impl Message {
    /// The whole message as it goes on the wire, length first.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        fn json(kind: Kind, value: &impl Serialize) -> Vec<u8> {
            // Plain structs of strings and numbers always serialize.
            let body = serde_json::to_vec(value).expect("message serializes");
            frame(kind, &body)
        }
        match self {
            Message::Hello(m) => json(Kind::Hello, m),
            Message::Welcome(m) => json(Kind::Welcome, m),
            Message::Error(m) => json(Kind::Error, m),
            Message::ListApps => frame(Kind::ListApps, b"{}"),
            Message::Apps(m) => json(Kind::Apps, m),
            Message::Launch(m) => json(Kind::Launch, m),
            Message::Watch => frame(Kind::Watch, b"{}"),
            Message::WindowOpened(m) => json(Kind::WindowOpened, m),
            Message::WindowChanged(m) => json(Kind::WindowChanged, m),
            Message::WindowClosed(m) => json(Kind::WindowClosed, m),
            Message::Video(v) => {
                let mut body = Vec::with_capacity(VIDEO_HEADER + v.data.len());
                body.extend_from_slice(&v.window.to_le_bytes());
                body.extend_from_slice(&v.width.to_le_bytes());
                body.extend_from_slice(&v.height.to_le_bytes());
                body.push(u8::from(v.keyframe));
                body.extend_from_slice(&v.micros.to_le_bytes());
                body.extend_from_slice(&v.data);
                frame(Kind::Video, &body)
            }
            Message::Pointer(m) => json(Kind::Pointer, m),
            Message::Button(m) => json(Kind::Button, m),
            Message::Scroll(m) => json(Kind::Scroll, m),
            Message::Key(m) => json(Kind::Key, m),
            Message::Text(m) => json(Kind::Text, m),
            Message::Resize(m) => json(Kind::Resize, m),
            Message::Close(m) => json(Kind::Close, m),
            Message::Focus(m) => json(Kind::Focus, m),
            Message::Keyframe(m) => json(Kind::Keyframe, m),
            Message::Menus(m) => json(Kind::Menus, m),
            Message::ActivateMenu(m) => json(Kind::ActivateMenu, m),
            Message::Clipboard(m) => json(Kind::Clipboard, m),
            Message::FileStart(m) => json(Kind::FileStart, m),
            Message::FileData(m) => {
                let mut body = Vec::with_capacity(4 + m.data.len());
                body.extend_from_slice(&m.file.to_le_bytes());
                body.extend_from_slice(&m.data);
                frame(Kind::FileData, &body)
            }
            Message::FileEnd(m) => json(Kind::FileEnd, m),
            Message::FileSaved(m) => json(Kind::FileSaved, m),
            Message::Files => frame(Kind::Files, b"{}"),
        }
    }
}

fn frame(kind: Kind, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + body.len());
    // A length past a u32 is past what any reader takes, so it is refused.
    let length = u32::try_from(body.len() + 1).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.push(kind as u8);
    out.extend_from_slice(body);
    out
}
