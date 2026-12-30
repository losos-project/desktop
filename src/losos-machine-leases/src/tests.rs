use super::{LeaseFile, Leases};
use std::path::Path;

/// A lease file with every kind of line that does not count.
fn record() -> &'static [u8] {
    b"100 52:54:00:00:00:0A 10.139.122.11 work 01:52:54:00:00:00:0a\n\
    10 52:54:00:00:00:02 10.139.122.12 * *\n\
    0 52:54:00:00:00:03 10.139.122.13 * *\n\
    duid 00:01:00:01:2f:0e\n\
    100 52:54:00:00:00:04 fd00::14 * *\n\
    100 x}add 10.139.122.15 * *\n\
    100 52:54:00:00:00:05 10.139.122.1"
}

#[test]
fn reads_the_leases_that_still_run() {
    let leases = Leases::at(record(), 50);
    assert_eq!(
        leases.pairs(),
        [
            ("52:54:00:00:00:0a".to_string(), [10, 139, 122, 11].into()),
            ("52:54:00:00:00:03".to_string(), [10, 139, 122, 13].into()),
        ]
    );
}

#[test]
fn a_machine_has_the_addresses_of_its_cards() {
    let card = |mac| format!("<interface type='network'><mac address='{mac}'/></interface>");
    let machine = |mac| format!("<domain><devices>{}</devices></domain>", card(mac));
    let leases = Leases::at(record(), 50);
    let address: std::net::Ipv4Addr = [10, 139, 122, 11].into();
    assert_eq!(leases.of(&machine("52:54:00:00:00:0A")), [address]);
    assert_eq!(leases.of(&machine("52:54:00:00:00:02")).len(), 0);
    assert_eq!(leases.of("<domain>").len(), 0);
}

#[test]
fn mac_addresses_are_checked_before_they_enter_nft() {
    assert!(Leases::is_mac("52:54:00:12:34:56"));
    assert!(!Leases::is_mac("52:54:00:12:34:zz"));
    assert!(!Leases::is_mac("52:54:00:12:34"));
}

#[test]
fn no_file_has_no_leases() {
    let missing = LeaseFile(Path::new("/nonexistent/leases"));
    assert_eq!(missing.leases().expect("no leases").pairs(), []);
}
