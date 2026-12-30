//! The host's half of the files machine for the PC's own drives
//! (docs/files-machine.md): internal disks, and cards in a reader that the
//! PC keeps. Nothing on the host mounts them. One is opened by handing its
//! partition to the files machine, as a stick is, so that no filesystem but
//! the system's own is read by the host's kernel.

mod drive;
mod hold;
mod listing;
mod machine;
mod open;
mod plug;
mod record;

pub use drive::Drive;
pub use hold::Hold;
pub use listing::Blocks;
pub use machine::{FilesMachine, Listed};
pub use open::Opening;
pub use plug::Plug;
pub use record::{Record, State};
