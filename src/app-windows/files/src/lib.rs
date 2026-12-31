//! A system's files, for the PC it runs on (docs/router.md#files). The PC
//! mounts them with sshfs, which speaks version 3 of SFTP, so this is a
//! server for that: over any connection, with no SSH around it, and on every
//! system that an app server runs on.

mod attributes;
mod client;
mod codes;
mod folder;
mod handles;
mod packet;
mod place;
mod reply;
mod server;
mod status;

pub use client::Client;
pub use server::Server;
