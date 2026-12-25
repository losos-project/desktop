//! The vsock ports the host's relay calls from.

use std::sync::atomic::{AtomicU32, Ordering};

/// The highest port the host side calls from. Linux lets only a process with
/// `CAP_NET_BIND_SERVICE` bind a vsock port below 1024, so a machine that
/// sees a call from one knows root on the host made it, and refuses any
/// other: an unprivileged host process can open a vsock connection to any
/// machine, but not from such a port.
pub const PRIVILEGED_PORTS: std::ops::RangeInclusive<u32> = 512..=1023;

/// The ports to try for the next call, the first of them one further along
/// than the last call's.
///
/// Vsock has no `TIME_WAIT`. A port is free again as soon as a call ends on the
/// host, while the machine may still hold that call's connection, and a new
/// call from the same port is then taken for the old one: it is reset, or cut
/// off by what the old one still sends. So a port rests while the others have
/// their turn.
pub fn next_ports() -> impl Iterator<Item = u32> {
    static CALLS: AtomicU32 = AtomicU32::new(0);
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
