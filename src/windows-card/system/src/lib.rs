//! What windows-card-server asks of Windows: memory in large pages that
//! programs can share, the pipe they come to, the port to the PC, and to
//! start an app that looks for its libraries elsewhere.

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod handle;
#[cfg(windows)]
mod libraries;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod privilege;
#[cfg(windows)]
mod program;
#[cfg(windows)]
mod random;
#[cfg(windows)]
mod section;
#[cfg(windows)]
mod stream;

#[cfg(windows)]
pub use app::App;
#[cfg(windows)]
pub use desktop::Desktop;
#[cfg(windows)]
pub use libraries::Libraries;
#[cfg(windows)]
pub use pipe::Pipe;
#[cfg(windows)]
pub use privilege::Privilege;
#[cfg(windows)]
pub use program::Program;
#[cfg(windows)]
pub use random::Random;
#[cfg(windows)]
pub use section::Section;
#[cfg(windows)]
pub use stream::Stream;
