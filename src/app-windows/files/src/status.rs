//! How a request went, when that is all there is to say.

use std::io;

use crate::{codes::Answer, reply::Reply};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Status {
    Done,
    End,
    NoSuchFile,
    Denied,
    BadMessage,
    Unsupported,
    /// Anything else, in the system's words.
    Failed(String),
}

impl Status {
    const fn number(&self) -> u32 {
        match self {
            Self::Done => 0,
            Self::End => 1,
            Self::NoSuchFile => 2,
            Self::Denied => 3,
            Self::Failed(_) => 4,
            Self::BadMessage => 5,
            Self::Unsupported => 8,
        }
    }

    fn words(&self) -> &str {
        match self {
            Self::Done => "done",
            Self::End => "end of file",
            Self::NoSuchFile => "no such file",
            Self::Denied => "permission denied",
            Self::BadMessage => "bad message",
            Self::Unsupported => "not supported",
            Self::Failed(why) => why,
        }
    }

    pub fn reply(&self, id: u32) -> Reply {
        let reply = Reply::answer(Answer::Status, id).number(self.number());
        reply.text(self.words().as_bytes()).text(b"en")
    }
}

impl From<io::Error> for Status {
    fn from(why: io::Error) -> Self {
        match why.kind() {
            io::ErrorKind::NotFound => Self::NoSuchFile,
            io::ErrorKind::PermissionDenied => Self::Denied,
            io::ErrorKind::Unsupported => Self::Unsupported,
            _ => Self::Failed(why.to_string()),
        }
    }
}
