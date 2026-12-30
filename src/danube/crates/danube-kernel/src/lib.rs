//! The calls danube-sandbox makes that are not safe in any library: what
//! runs in a container between Hakoniwa's fork and the program ([`Entry`]),
//! and asking virtio-gpu whether it draws in 3D ([`VirtioGpu`]). What the
//! sandbox lets a program do is danube-sandbox's decision.

mod enter;
mod entry;
mod gpu;

pub use entry::Entry;
pub use gpu::VirtioGpu;
