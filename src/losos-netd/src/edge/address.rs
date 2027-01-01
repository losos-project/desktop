//! Which addresses an exit may be at: on the internet, and off this
//! machine's own networks.

use std::net::IpAddr;

use losos_edge_path::Net;
use losos_public_address::Internet;

/// Whether an exit's addresses may carry the PC's traffic.
///
/// # Errors
/// Says why not: there is no address, or one is not public or is on one of
/// `nets`, the networks this machine is on.
pub fn exit_addresses_ok(what: &str, addrs: &[IpAddr], nets: &[Net]) -> Result<(), String> {
    if addrs.is_empty() {
        return Err(format!("{what} has no address"));
    }
    if let Some(a) = addrs.iter().find(|a| !Internet::contains(**a)) {
        return Err(format!("{what} is at {a}, which is not on the internet"));
    }
    if let Some(a) = addrs.iter().find(|a| nets.iter().any(|n| n.contains(**a))) {
        return Err(format!("{what} is at {a}, on this computer's own network"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_carries_the_traffic() {
        let lan = Net {
            addr: "203.0.114.0".parse().unwrap(),
            len: 24,
        };
        let ok = |a: &str| exit_addresses_ok("x", &[a.parse().unwrap()], &[lan]);
        assert!(ok("1.1.1.1").is_ok());
        assert!(ok("192.168.1.7").is_err());
        assert!(ok("100.64.0.1").is_err());
        assert!(ok("fd00::1").is_err());
        // 6to4, with a private address inside.
        assert!(ok("2002:a00:1::1").is_err());
        // Public, but the person's own network: a box on a public subnet.
        assert!(ok("203.0.114.9").is_err());
        assert!(exit_addresses_ok("x", &[], &[]).is_err());
        // One bad address of several is enough.
        assert!(exit_addresses_ok(
            "x",
            &["1.1.1.1".parse().unwrap(), "10.0.0.1".parse().unwrap()],
            &[]
        )
        .is_err());
    }
}
