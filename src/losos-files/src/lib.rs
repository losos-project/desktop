//! The host's half of the files machine for the PC's own drives
//! (docs/files-machine.md): internal disks, and cards in a reader that the
//! PC keeps. Nothing on the host mounts them. One is opened by handing its
//! partition to the files machine, as a stick is, and so is the image of a
//! disc: the host's kernel reads no filesystem but the system's own.

mod disc;
mod drive;
mod folder;
mod hold;
mod listed;
mod listing;
mod machine;
mod open;
mod password;
mod plug;
mod record;
mod watch;

pub use disc::{Disc, Drawer};
pub use drive::Drive;
pub use folder::Folder;
pub use hold::Hold;
pub use listed::Listed;
pub use listing::Blocks;
pub use machine::FilesMachine;
pub use open::Opening;
pub use password::Password;
pub use plug::Plug;
pub use record::{Record, State};
