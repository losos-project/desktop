//! What the check says of an app.

use serde::Serialize;

use crate::{
    elf::{Elf, Kind},
    judge::Preload,
};

/// A reason an app would stop working.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case", tag = "problem")]
pub enum Problem {
    /// The program has an allocator of its own, and the preloaded one takes
    /// over a function that called it before.
    TakesOver { program: String, function: String },
    /// A library gives out memory the preloaded allocator would take back.
    Mixes { library: String, function: String },
    /// The app brings a C library too old for the preloaded one.
    OldLibc { library: String, lacks: String },
}

/// A reason the allocator does not protect one of an app's programs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unprotected {
    /// It has an allocator of its own, as browsers do.
    OwnAllocator,
    /// It is linked statically, as Go's are.
    Static,
    /// It is a 32-bit program.
    Bits32,
    /// The app sets `LD_PRELOAD` itself.
    PreloadsItself,
}

/// What the check says of one app.
#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    pub name: String,
    pub runtime: String,
    pub problems: Vec<Problem>,
    pub unprotected: Vec<Unprotected>,
}

impl Unprotected {
    /// Why the allocator does not protect a program, if it does not.
    pub fn of(elf: &Elf) -> Option<Self> {
        match elf.kind {
            Kind::Program if Preload::allocates(elf) => Some(Self::OwnAllocator),
            Kind::Static => Some(Self::Static),
            Kind::Bits32 => Some(Self::Bits32),
            Kind::Program | Kind::Library => None,
        }
    }

    /// The reason in the report's words.
    pub fn reason(self) -> &'static str {
        match self {
            Self::OwnAllocator => "has an allocator of its own",
            Self::Static => "has a statically linked program",
            Self::Bits32 => "has a 32-bit program",
            Self::PreloadsItself => "sets LD_PRELOAD itself",
        }
    }
}

impl Problem {
    /// The problem in the report's words.
    pub fn reason(&self) -> String {
        match self {
            Self::TakesOver { program, function } => {
                format!("`{program}` has its own allocator, but gets `{function}` from the preload")
            }
            Self::Mixes { library, function } => {
                format!(
                    "`{library}` gives out memory with `{function}` that the preload takes back"
                )
            }
            Self::OldLibc { library, lacks } => {
                format!("`{library}` is a C library without `{lacks}`, so programs do not start")
            }
        }
    }
}
