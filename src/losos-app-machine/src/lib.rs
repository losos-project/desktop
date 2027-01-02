//! Runs each Flatpak app apart from the rest of the computer
//! (docs/flatpak-apps.md, docs/app-machines.md).
//!
//! [`Flatpak`] is `flatpak` on the host. `flatpak run` opens an app under
//! Flatpak's own sandbox, within namespaces that [`Inside`] furnishes, and
//! with less than its permissions ask for. For a downloaded file it starts a
//! container with a kernel of its own instead, a libkrun machine, through
//! rootless Podman, and in it [`Guest`] runs the app under Flatpak's sandbox.
//! The app reaches the desktop over a few sockets of the host's, each at a
//! vsock port of the machine's ([`Port`]): its windows, its part of the
//! session bus and, if it may, sound.

mod answer;
mod auth;
mod background;
mod bridge;
mod bus;
mod card;
mod container;
mod direct;
mod documents;
mod downloaded;
mod drawing;
mod earlier;
mod engine;
mod environment;
mod files;
mod flatpak;
mod folders;
mod graft;
mod guest;
mod hold;
mod home;
mod inside;
mod instance;
mod jit;
mod keeper;
mod limits;
mod machine;
mod menus;
mod message;
mod names;
mod nearby;
mod network;
mod overrides;
mod own;
mod owned;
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
mod taken;
mod terminal;
mod tool;
mod walls;
mod windows;
mod x_server;

pub use card::Card;
pub use flatpak::Flatpak;
pub use guest::Guest;
pub use inside::Inside;
pub use port::Port;
pub use portal::Caller;
pub use spawner::Spawner;
pub use x_server::XServer;
