//! What Windows and the PC say about the graphics card. A program's Vulkan driver talks to windows-card-server on a named pipe:
//! [`Ask`] and [`Answer`]. windows-card-server passes it on to the PC with
//! the program's number, over one serial port: [`ToPc`] and [`FromPc`].

mod answer;
mod ask;
mod frame;
mod from_pc;
mod kind;
mod parts;
mod to_pc;

pub use answer::Answer;
pub use ask::{Ask, Place, Submission, Use};
pub use frame::{Frames, Message};
pub use from_pc::FromPc;
pub use kind::Kind;
pub use to_pc::{Cookie, ToPc};

/// The most that one message may hold, its header apart.
#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub enum Limit {
    /// What a program's driver sends at once.
    Program = (1 << 20) + 64,
    /// The same with the program's number, or the cookies of 128 GiB.
    Pc = (1 << 20) + 128,
}

/// What the pipe and the port are called.
#[derive(Clone, Copy, Debug)]
pub enum Name {
    Pipe,
    Port,
}

impl Name {
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Pipe => "losos-card",
            Self::Port => "org.losos.card",
        }
    }
}

/// Every page that Windows gives to the card is a large one.
#[derive(Clone, Copy, Debug)]
#[repr(u64)]
pub enum Page {
    Large = 2 << 20,
}

impl Page {
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self as u64
    }
}
