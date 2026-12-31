//! What a file that somebody downloaded is, told from what is in it, and
//! which system it is for (docs/packages.md). The package portal, Router and
//! the Store ask this before anything opens the file.

mod bytes;
mod disc;
mod holds;
mod kind;
mod program;
mod system;
mod zip;

pub use holds::Holds;
pub use kind::Kind;
pub use program::Program;
pub use system::System;
