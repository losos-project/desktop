//! Apps of a person's own machine whose desktop is Wayland, in windows of
//! this one (docs/linux-apps.md#how-it-works). [`Desktop`] is this PC's half and
//! [`Server`] the machine's. Both speak app-windows' messages over the
//! machine's vsock, which is the person's alone, so there is no token. An
//! app's windows come by themselves, through waypipe.

mod call;
mod desktop;
mod files;
mod machine;
mod served;
mod windows;

pub use call::Call;
pub use desktop::Desktop;
pub use files::Files;
pub use machine::Machine;
pub use served::{Guest, Server, Waypipe};
pub use windows::Windows;

/// The machine's vsock ports that never change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Port {
    /// This PC's sound server for apps, which machines connect to.
    Sound = 7352,
    /// The machine's app server, which this PC connects to.
    Apps = 7355,
}

impl Port {
    #[must_use]
    pub const fn number(self) -> u32 {
        self as u32
    }
}
