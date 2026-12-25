//! The gaming machine (docs/gaming-machine.md): a Windows machine, or an
//! Ubuntu one for Fortnite (docs/games-machine.md), given a graphics card
//! of its own, while the desktop draws on the other card or on the
//! processor.
//!
//! gpu.rs picks the card and moves it to vfio-pci at boot, domain.rs writes
//! the machine's libvirt definition, defined.rs the one that replaces it,
//! host.rs reads what the host has to give it, linux.rs makes the Ubuntu
//! flavour, and reserve.rs keeps which card a person chose.

pub mod defined;
pub mod domain;
pub mod gpu;
pub mod host;
pub mod linux;
pub mod reserve;
