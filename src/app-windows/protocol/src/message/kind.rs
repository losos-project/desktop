//! The type byte of each message on the wire.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Kind {
    Hello = 0x01,
    Welcome = 0x02,
    Error = 0x03,
    ListApps = 0x10,
    Apps = 0x11,
    Launch = 0x12,
    Watch = 0x20,
    WindowOpened = 0x21,
    WindowChanged = 0x22,
    WindowClosed = 0x23,
    Video = 0x24,
    Pointer = 0x30,
    Button = 0x31,
    Scroll = 0x32,
    Key = 0x33,
    Resize = 0x34,
    Close = 0x35,
    Focus = 0x36,
    Keyframe = 0x37,
    Text = 0x38,
    Menus = 0x40,
    ActivateMenu = 0x41,
    Clipboard = 0x50,
    FileStart = 0x60,
    FileData = 0x61,
    FileEnd = 0x62,
    FileSaved = 0x63,
    Files = 0x64,
}

impl Kind {
    const fn all() -> [Self; 28] {
        [
            Self::Hello,
            Self::Welcome,
            Self::Error,
            Self::ListApps,
            Self::Apps,
            Self::Launch,
            Self::Watch,
            Self::WindowOpened,
            Self::WindowChanged,
            Self::WindowClosed,
            Self::Video,
            Self::Pointer,
            Self::Button,
            Self::Scroll,
            Self::Key,
            Self::Resize,
            Self::Close,
            Self::Focus,
            Self::Keyframe,
            Self::Text,
            Self::Menus,
            Self::ActivateMenu,
            Self::Clipboard,
            Self::FileStart,
            Self::FileData,
            Self::FileEnd,
            Self::FileSaved,
            Self::Files,
        ]
    }

    pub fn of(byte: u8) -> Option<Self> {
        Self::all().into_iter().find(|kind| *kind as u8 == byte)
    }
}
