use std::ffi::c_int;
use std::fmt;

/// Why the renderer did not do what it was asked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// Only the process's first thread can start it.
    OtherThread,
    TooLong,
    NoSuchRing,
    /// virglrenderer's own number for what failed.
    Refused {
        what: &'static str,
        number: c_int,
    },
}

impl Failure {
    pub(crate) const fn check(what: &'static str, number: c_int) -> Result<(), Self> {
        match number {
            0 => Ok(()),
            number => Err(Self::Refused { what, number }),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::OtherThread => f.write_str("only the first thread can start virglrenderer"),
            Self::TooLong => f.write_str("a number is too large for virglrenderer"),
            Self::NoSuchRing => f.write_str("a program has 64 rings at most"),
            Self::Refused { what, number } => {
                write!(f, "virglrenderer could not {what} ({number})")
            }
        }
    }
}

impl std::error::Error for Failure {}
