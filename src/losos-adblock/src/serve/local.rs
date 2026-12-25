//! The names that only the local network can answer.

/// Names only the local network can answer, which still go to its server
/// in plain DNS with encrypted DNS on: a resolver on the internet has no
/// answer for them, and the network sees them either way when the
/// connection is made. RFC 8375's home.arpa, the private-use names routers
/// hand out, and the reverse zones of RFC 1918 and RFC 4193 addresses.
/// `.local` is mDNS, which resolved answers itself.
const LOCAL_ZONES: &[&str] = &[
    "home.arpa",
    "lan",
    "home",
    "internal",
    "localdomain",
    "intranet",
    "10.in-addr.arpa",
    "168.192.in-addr.arpa",
    "16.172.in-addr.arpa",
    "17.172.in-addr.arpa",
    "18.172.in-addr.arpa",
    "19.172.in-addr.arpa",
    "20.172.in-addr.arpa",
    "21.172.in-addr.arpa",
    "22.172.in-addr.arpa",
    "23.172.in-addr.arpa",
    "24.172.in-addr.arpa",
    "25.172.in-addr.arpa",
    "26.172.in-addr.arpa",
    "27.172.in-addr.arpa",
    "28.172.in-addr.arpa",
    "29.172.in-addr.arpa",
    "30.172.in-addr.arpa",
    "31.172.in-addr.arpa",
    "254.169.in-addr.arpa",
    "d.f.ip6.arpa",
];

/// Whether `name` is in one of the `LOCAL_ZONES`.
pub fn is_local(name: &str) -> bool {
    LOCAL_ZONES.iter().any(|zone| {
        name == *zone
            || name
                .strip_suffix(zone)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_local_names() {
        assert!(is_local("router.lan"));
        assert!(is_local("lan"));
        assert!(is_local("nas.home.arpa"));
        assert!(is_local("1.1.168.192.in-addr.arpa"));
        assert!(!is_local("plan"));
        assert!(!is_local("example.com"));
        assert!(!is_local("1.1.1.1.in-addr.arpa"));
    }
}
