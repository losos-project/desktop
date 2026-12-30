use std::io;

/// What a message is. The same number means the same on the pipe and on the
/// serial port; `vulkan/vn_renderer_losos.h` has the pipe's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Kind {
    Open = 1,
    Allocate = 2,
    Free = 3,
    Submit = 4,
    Close = 5,
    Section = 6,
    Drop = 7,
    Opened = 65,
    Allocated = 66,
    Retired = 67,
    Placed = 68,
    Freed = 69,
    Lost = 70,
    Hello = 71,
}

impl Kind {
    /// Every kind there is.
    const fn all() -> [Self; 14] {
        [
            Self::Open,
            Self::Allocate,
            Self::Free,
            Self::Submit,
            Self::Close,
            Self::Section,
            Self::Drop,
            Self::Opened,
            Self::Allocated,
            Self::Retired,
            Self::Placed,
            Self::Freed,
            Self::Lost,
            Self::Hello,
        ]
    }
}

impl TryFrom<u32> for Kind {
    type Error = io::Error;

    fn try_from(number: u32) -> io::Result<Self> {
        Self::all()
            .into_iter()
            .find(|kind| *kind as u32 == number)
            .ok_or_else(|| {
                let text = format!("no message has the kind {number}");
                io::Error::new(io::ErrorKind::InvalidData, text)
            })
    }
}
