//! Every message there is, and whether it is a picture.
//!
//! `encode` and `decode` turn one into its bytes and back; `kind` holds the
//! type byte of each.

mod decode;
mod encode;
mod kind;

use crate::{
    ActivateMenu, AppInfo, Button, Clipboard, ErrorMessage, FileData, FileRef, FileSaved,
    FileStart, Hello, Key, Launch, Menus, Pointer, Resize, Scroll, Text, Video, Welcome,
    WindowInfo, WindowRef,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// Host: the first message, before anything else is answered.
    Hello(Hello),
    /// Guest: the answer to a [`Message::Hello`] it accepts.
    Welcome(Welcome),
    /// Guest: why it is about to hang up, or why a request failed.
    Error(ErrorMessage),

    /// Host: asks for [`Message::Apps`].
    ListApps,
    Apps(Vec<AppInfo>),
    /// Host: starts an app, or brings it forward when it runs.
    Launch(Launch),

    /// Host: send me windows. Until then a connection gets none, so one
    /// that only lists or launches apps costs the guest no capture.
    Watch,
    WindowOpened(WindowInfo),
    WindowChanged(WindowInfo),
    WindowClosed(WindowRef),
    Video(Video),

    Pointer(Pointer),
    Button(Button),
    Scroll(Scroll),
    Key(Key),
    Text(Text),
    Resize(Resize),
    Close(WindowRef),
    /// Host: this window has the host's focus, so the guest should raise it
    /// and give it its keyboard.
    Focus(WindowRef),
    /// Host: the next picture of this window should be a keyframe, for a
    /// decoder that lost its place.
    Keyframe(WindowRef),

    Menus(Menus),
    ActivateMenu(ActivateMenu),

    Clipboard(Clipboard),

    FileStart(FileStart),
    FileData(FileData),
    /// Host: the last piece of the file has been sent.
    FileEnd(FileRef),
    FileSaved(FileSaved),
    /// Host: from here on this connection is SFTP both ways, for the guest's
    /// own files (docs/router.md#files).
    Files,
}

/// The fixed part of a video message: window, width, height, flags, time.
const VIDEO_HEADER: usize = 4 + 4 + 4 + 1 + 8;

impl Message {
    /// Whether this is a picture, which a sender may drop when the other
    /// end falls behind, as long as the next one it sends is a keyframe.
    #[must_use]
    pub fn is_video(&self) -> bool {
        matches!(self, Message::Video(_))
    }
}
