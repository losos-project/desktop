//! How large an app's machine is.

use std::thread::available_parallelism;

/// The most of the computer an app may use. The memory is a limit, not a
/// share set aside: the host gives a page once the machine touches it.
#[derive(Debug, Eq, PartialEq)]
pub struct Size {
    pub cpus: usize,
    pub mebibytes: u64,
}

impl Size {
    /// Half the computer's memory and as many processors as it has, up to
    /// 8 of each: what a browser or an editor takes without squeezing it.
    pub fn for_an_app() -> Self {
        let memory = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let mut size = Self::on(available_parallelism().map_or(2, usize::from), &memory);
        if let Some(mb) = std::env::var("TRIAL_MB").ok().and_then(|mb| mb.parse().ok()) {
            size.mebibytes = mb;
        }
        size
    }

    fn on(processors: usize, memory: &str) -> Self {
        let kibibytes: u64 = memory
            .lines()
            .find_map(|line| line.strip_prefix("MemTotal:"))
            .and_then(|total| total.split_whitespace().next()?.parse().ok())
            .unwrap_or(4 << 20);
        Self {
            cpus: processors.clamp(1, 8),
            mebibytes: (kibibytes / 1024 / 2).clamp(1024, 8192),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_memory_within_limits() {
        let of =
            |processors, kibibytes: u64| Size::on(processors, &format!("MemTotal: {kibibytes} kB"));
        assert_eq!(
            of(4, 8 << 20),
            Size {
                cpus: 4,
                mebibytes: 4096
            }
        );
        assert_eq!(
            of(32, 64 << 20),
            Size {
                cpus: 8,
                mebibytes: 8192
            }
        );
        assert_eq!(
            of(1, 1 << 20),
            Size {
                cpus: 1,
                mebibytes: 1024
            }
        );
    }
}
