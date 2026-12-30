//! The machines on this computer: their definitions, who may change them, and
//! how each one's QEMU is started.

#![forbid(unsafe_code)]

mod agent;
mod arguments;
mod caller;
mod carry;
mod definition;
mod edit;
mod error;
mod host;
mod keeper;
mod name;
mod order;
mod qcow2;
mod service;
mod store;
mod unit;
mod volumes;
mod wants;

pub use agent::Agent;
pub use carry::Libvirt;
pub use error::{Error, Result};
pub use keeper::{Keeper, Proposal};
pub use name::Name;
pub use order::Order;
pub use service::Service;
pub use store::{Note, Store};
pub use unit::Unit;
pub use volumes::Volumes;
pub use wants::Wants;

#[cfg(test)]
mod tests;
