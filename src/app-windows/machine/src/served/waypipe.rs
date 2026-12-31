//! What sends an app's windows to the PC.

use std::{ffi::OsStr, process::Command};

/// `waypipe server`, for one app.
#[derive(Clone, Copy, Debug)]
pub struct Waypipe {
    port: u32,
}

impl Waypipe {
    /// The one that sends windows to `port` of the PC.
    pub(super) const fn to(port: u32) -> Self {
        Self { port }
    }

    /// `waypipe`, with `options` of the system's own, and an app to run under
    /// it. Nothing is compressed, as the bytes never leave the PC's memory,
    /// and buffers of a graphics card's own stay out of it.
    #[must_use]
    pub fn run(self, waypipe: impl AsRef<OsStr>, options: &[&str]) -> Command {
        let mut command = Command::new(waypipe);
        command
            .args(["--no-gpu", "--compress", "none"])
            .args(options)
            .args(["--vsock", "--socket"])
            .args([&self.port.to_string(), "server", "--"])
            // What Vulkan drew on the card comes through waypipe as shared
            // memory, so Mesa is not to look for buffers of the card's own.
            .env("MESA_VK_WSI_DEBUG", "sw");
        command
    }
}
