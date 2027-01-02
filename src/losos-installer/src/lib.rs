//! The installer's pieces, as a library, so `tests/` can drive each one
//! against a fixture tree instead of a machine.
//!
//! The binary is the backend `derisk installer` talks to (`serve.rs`). What
//! it installs is not decided here: systemd-repart lays out the disk from
//! definitions the OS wrote, and systemd-sysupdate fills a /usr slot from
//! transfers the OS wrote (nixos/installer/session.nix). This crate offers
//! the disks and runs the two in order. Joining a network moved to derisk,
//! which does it the same way on the ISO and on an installed system.
//!
//! A medium built from an OS with LosOS's layout on (`losos.storage.stateless`)
//! installs that instead, as LosOS's `losos-ctl install` does: disko, a TPM2
//! token and `nixos-install` of a closure the medium carries ([`stateless`]).
pub mod attestation;
pub mod busy;
pub mod catalogue;
pub mod choice;
mod confined;
pub mod disks;
pub mod encrypt;
pub mod events;
pub mod github;
pub mod held;
pub mod install;
pub mod layout;
pub mod report;
pub mod request;
pub mod serve;
pub mod signature;
pub mod smallest;
pub mod spread;
pub mod stage;
pub mod stateless;
