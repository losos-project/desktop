//! Runs each Flatpak app in a libkrun machine of its own, through rootless
//! Podman (docs/app-machines.md).
//!
//! Flatpak and its apps are installed on the host, but no app's code runs
//! there. [`Flatpak`] is `flatpak` on the host: `flatpak run` starts a
//! [`Machine`], and in it [`Guest`] runs the app under Flatpak's own sandbox.
//! The app reaches the desktop over a few sockets of the host's, each at a
//! vsock port of the machine's ([`Port`]): its windows, its part of the
//! session bus and, if it may, sound.

mod answer;
mod auth;
mod background;
mod bridge;
mod bus;
mod card;
mod documents;
mod earlier;
mod files;
mod flatpak;
mod folders;
mod guest;
mod hold;
mod instance;
mod machine;
mod message;
mod names;
mod permissions;
mod person;
mod port;
mod portal;
mod request;
mod retrieval;
mod root;
mod secrets;
mod session;
mod size;
mod spawner;
mod tool;
mod walls;
mod windows;

pub use flatpak::Flatpak;
pub use guest::Guest;
pub use port::Port;
pub use portal::Caller;
pub use spawner::Spawner;
