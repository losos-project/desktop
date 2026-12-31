//! SFTP's numbers.

/// What the other end asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Request {
    Init = 1,
    Open = 3,
    Close = 4,
    Read = 5,
    Write = 6,
    LinkStat = 7,
    HandleStat = 8,
    SetStat = 9,
    SetHandleStat = 10,
    OpenFolder = 11,
    ReadFolder = 12,
    Remove = 13,
    MakeFolder = 14,
    RemoveFolder = 15,
    RealPath = 16,
    Stat = 17,
    Rename = 18,
    ReadLink = 19,
    MakeLink = 20,
    Extended = 200,
}

impl Request {
    const fn all() -> [Self; 20] {
        [
            Self::Init,
            Self::Open,
            Self::Close,
            Self::Read,
            Self::Write,
            Self::LinkStat,
            Self::HandleStat,
            Self::SetStat,
            Self::SetHandleStat,
            Self::OpenFolder,
            Self::ReadFolder,
            Self::Remove,
            Self::MakeFolder,
            Self::RemoveFolder,
            Self::RealPath,
            Self::Stat,
            Self::Rename,
            Self::ReadLink,
            Self::MakeLink,
            Self::Extended,
        ]
    }

    pub fn of(number: u8) -> Option<Self> {
        Self::all().into_iter().find(|one| *one as u8 == number)
    }
}

/// What it is answered with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Answer {
    Version = 2,
    Status = 101,
    Handle = 102,
    Data = 103,
    Names = 104,
    Attributes = 105,
}

/// How a file is opened, as bits.
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
pub enum How {
    Read = 0x01,
    Write = 0x02,
    Append = 0x04,
    Create = 0x08,
    Truncate = 0x10,
    New = 0x20,
}

impl How {
    pub const fn is_in(self, bits: u32) -> bool {
        bits & self as u32 != 0
    }
}
