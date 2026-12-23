//! `flatpak` in the host's terminal, run in the Flatpak machine.
//!
//! The host has no Flatpak: it runs in a machine of its own
//! (docs/hypervisor.md, "The Flatpak machine"). The `flatpak` here starts
//! that machine if it is off, runs its `flatpak` there, and joins the two
//! ends, so its apps are the ones the Store shows.

mod address;
mod agent;
mod files;
mod helper;
mod host;
mod job;
mod launch;
mod link;
mod runner;
mod started;
mod terminal;
mod visit;
mod wire;

pub use address::Address;
pub use agent::{Agent, Ended};
pub use files::Files;
pub use helper::Helper;
pub use host::Host;
pub use job::Job;
pub use launch::{Launch, UserUnit};
pub use link::Link;
pub use runner::Runner;
pub use started::Started;
pub use terminal::{RawMode, Terminal};
pub use visit::Visit;
pub use wire::{Size, Tag, Token};

#[cfg(test)]
mod tests;
