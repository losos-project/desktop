//! The vsock ports the host's relay calls from.

use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;

/// The highest port the host side calls from. Linux lets only a process with
/// `CAP_NET_BIND_SERVICE` bind a vsock port below 1024, so a machine that
/// sees a call from one knows root on the host made it, and refuses any
/// other: an unprivileged host process can open a vsock connection to any
/// machine, but not from such a port.
pub const PRIVILEGED_PORTS: std::ops::RangeInclusive<u32> = 512..=1023;

/// The ports to try for the next call, from one past the last call's.
///
/// Vsock has no `TIME_WAIT`: a machine may still hold the last call from a
/// port, and resets the next one from it. So a port rests while the others have
/// their turn, and a program run for each call starts at its process ID.
pub fn next_ports() -> impl Iterator<Item = u32> {
    static CALLS: LazyLock<AtomicU32> = LazyLock::new(|| AtomicU32::new(process::id()));
    ports_for_call(CALLS.fetch_add(1, Ordering::Relaxed))
}

/// Each of [`PRIVILEGED_PORTS`] once, as the `n`th call tries them.
fn ports_for_call(n: u32) -> impl Iterator<Item = u32> {
    let (first, last) = PRIVILEGED_PORTS.into_inner();
    let count = last - first + 1;
    (0..count).map(move |i| first + n.wrapping_add(i) % count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_port_rests_after_a_call() {
        // Calls one after another, each with every port free.
        let used: BTreeSet<u32> = PRIVILEGED_PORTS
            .filter_map(|_| next_ports().next())
            .collect();
        assert!(used.into_iter().eq(PRIVILEGED_PORTS));
    }

    #[test]
    fn a_call_tries_every_port() {
        // From the last count of calls too, before it starts over at 0.
        for n in [0, 7, u32::MAX] {
            let tried: BTreeSet<u32> = ports_for_call(n).collect();
            assert_eq!(ports_for_call(n).count(), tried.len());
            assert!(tried.into_iter().eq(PRIVILEGED_PORTS));
        }
        assert_ne!(ports_for_call(u32::MAX).next(), ports_for_call(0).next());
    }
}
