//! Which addresses an exit may be at: on the internet, and off this
//! machine's own networks.

use std::net::{IpAddr, Ipv4Addr};

use losos_edge_path::Net;

/// An address on the internet: none of what is private, shared, local,
/// documentation, multicast or reserved.
#[must_use]
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                public_v4(v4)
            } else {
                let s = v6.segments();
                !(v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (s[0] & 0xfe00) == 0xfc00
                    || (s[0] & 0xffc0) == 0xfe80
                    || (s[0] == 0x2001 && s[1] == 0x0db8)
                    || (s[0] == 0x64 && s[1] == 0xff9b))
            }
        }
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 198 && (o[1] & 0xfe) == 18)
        || o[0] >= 240)
}

/// Whether an exit's addresses may carry the PC's traffic.
///
/// # Errors
/// Says why not: there is no address, or one is not public or is on one of
/// `nets`, the networks this machine is on.
pub fn exit_addresses_ok(what: &str, addrs: &[IpAddr], nets: &[Net]) -> Result<(), String> {
    if addrs.is_empty() {
        return Err(format!("{what} has no address"));
    }
    if let Some(a) = addrs.iter().find(|a| !public(**a)) {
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
