//! QEMU's own monitor, on the socket dockur opens for it in the guest's
//! container.

use crate::{guest::Guest, tool::Tool};

/// The monitor of a guest's QEMU.
pub struct Monitor(pub Guest);

impl Monitor {
    /// The answer comes before the pause ends; `nc` then hangs up at once,
    /// since QEMU listens to one caller at a time and dockur calls too.
    const ASK: &str = "{ echo \"$0\"; sleep 0.2; } | nc -q 0 -w 1 -U /run/shm/monitor.sock";

    /// Whether QEMU has paused the guest because its disk file could not
    /// grow. It does so rather than have the guest see a write fail, so the
    /// guest and its disk are as they were.
    pub fn is_out_of_room(&self) -> bool {
        self.ask("info status")
            .is_some_and(|answer| answer.contains("paused (io-error)"))
    }

    /// Has a paused guest go on with the write that did not fit. One that
    /// still does not fit pauses it again.
    pub fn resume(&self) {
        self.ask("cont");
    }

    fn ask(&self, command: &str) -> Option<String> {
        let shell = ["exec", self.0.name(), "sh", "-c", Self::ASK, command];
        Tool::new("podman", shell).read()
    }
}
