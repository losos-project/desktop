//! `PureDarwin`'s apps on this desktop (docs/macos-apps.md#puredarwin).
//!
//! `darwin-app-server` runs in the machine, lists its apps and starts them;
//! `puredarwin-apps` asks it to, from here. Both speak app-windows' messages,
//! over the machine's vsock, which is the person's alone, so there is no
//! token. An app's windows come by themselves, through waypipe.

mod call;
mod machine;
mod windows;

pub use call::Call;
pub use machine::Machine;
pub use windows::Windows;

/// The vsock port the machine's app server listens on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Port {
    Apps = 7355,
}
