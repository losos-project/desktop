//! Whether this PC's swap can take a system's memory.

use std::{fs, path::Path};

/// The swap that is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Swap {
    free: u64,
    /// On a disk that turns, a system would take minutes to come back.
    turns: bool,
}

impl Swap {
    pub fn now() -> Self {
        let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
        let turns = Self::disks(&read("/proc/swaps")).any(|disk| {
            let device = fs::canonicalize(disk).unwrap_or_default();
            let name = device.file_name().unwrap_or_default();
            let queue = Path::new("/sys/class/block")
                .join(name)
                .join("queue/rotational");
            fs::read_to_string(queue).is_ok_and(|turns| turns.trim() == "1")
        });
        Self {
            free: Self::free(&read("/proc/meminfo")),
            turns,
        }
    }

    /// Whether `bytes` fit, with a gigabyte left for the PC itself.
    pub const fn takes(self, bytes: u64) -> bool {
        !self.turns && self.free > bytes.saturating_add(1 << 30)
    }

    fn free(meminfo: &str) -> u64 {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix("SwapFree:")?.strip_suffix("kB"))
            .and_then(|kilobytes| kilobytes.trim().parse::<u64>().ok())
            .map_or(0, |kilobytes| kilobytes * 1024)
    }

    fn disks(swaps: &str) -> impl Iterator<Item = &str> {
        let lines = swaps.lines().skip(1);
        lines.filter_map(|line| line.split_whitespace().next())
    }
}

#[cfg(test)]
mod tests;
