//! A message as the bytes that go on the wire.

use serde::Serialize;

use super::{kind, Message, VIDEO_HEADER};

impl Message {
    /// The whole message as it goes on the wire, length first.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        fn json(kind: u8, value: &impl Serialize) -> Vec<u8> {
            // Plain structs of strings and numbers always serialize.
            let body = serde_json::to_vec(value).expect("message serializes");
            frame(kind, &body)
        }
        match self {
            Message::Hello(m) => json(kind::HELLO, m),
            Message::Welcome(m) => json(kind::WELCOME, m),
            Message::Error(m) => json(kind::ERROR, m),
            Message::ListApps => frame(kind::LIST_APPS, b"{}"),
            Message::Apps(m) => json(kind::APPS, m),
            Message::Launch(m) => json(kind::LAUNCH, m),
            Message::Watch => frame(kind::WATCH, b"{}"),
            Message::WindowOpened(m) => json(kind::WINDOW_OPENED, m),
            Message::WindowChanged(m) => json(kind::WINDOW_CHANGED, m),
            Message::WindowClosed(m) => json(kind::WINDOW_CLOSED, m),
            Message::Video(v) => {
                let mut body = Vec::with_capacity(VIDEO_HEADER + v.data.len());
                body.extend_from_slice(&v.window.to_le_bytes());
                body.extend_from_slice(&v.width.to_le_bytes());
                body.extend_from_slice(&v.height.to_le_bytes());
                body.push(u8::from(v.keyframe));
                body.extend_from_slice(&v.micros.to_le_bytes());
                body.extend_from_slice(&v.data);
                frame(kind::VIDEO, &body)
            }
            Message::Pointer(m) => json(kind::POINTER, m),
            Message::Button(m) => json(kind::BUTTON, m),
            Message::Scroll(m) => json(kind::SCROLL, m),
            Message::Key(m) => json(kind::KEY, m),
            Message::Text(m) => json(kind::TEXT, m),
            Message::Resize(m) => json(kind::RESIZE, m),
            Message::Close(m) => json(kind::CLOSE, m),
            Message::Focus(m) => json(kind::FOCUS, m),
            Message::Keyframe(m) => json(kind::KEYFRAME, m),
            Message::Menus(m) => json(kind::MENUS, m),
            Message::ActivateMenu(m) => json(kind::ACTIVATE_MENU, m),
            Message::Clipboard(m) => json(kind::CLIPBOARD, m),
            Message::FileStart(m) => json(kind::FILE_START, m),
            Message::FileData(m) => {
                let mut body = Vec::with_capacity(4 + m.data.len());
                body.extend_from_slice(&m.file.to_le_bytes());
                body.extend_from_slice(&m.data);
                frame(kind::FILE_DATA, &body)
            }
            Message::FileEnd(m) => json(kind::FILE_END, m),
            Message::FileSaved(m) => json(kind::FILE_SAVED, m),
        }
    }
}

fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + body.len());
    // A length past a u32 is past what any reader takes, so it is refused.
    let length = u32::try_from(body.len() + 1).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.push(kind);
    out.extend_from_slice(body);
    out
}
