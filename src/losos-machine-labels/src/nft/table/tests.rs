use super::*;

#[test]
fn a_label_reaches_its_own_and_red_nothing() {
    let table = table();
    assert!(table.contains("iifname @blue oifname @blue accept"));
    assert!(table.contains("iifname @unlabelled oifname @unlabelled accept"));
    assert!(!table.contains("iifname @red oifname"));
    assert!(table.contains("chain output"));
    assert!(table.contains("meta mark & 0xffff0000 == 0x4c060000 oifname @boxes accept"));
    assert!(table.contains("meta mark & 0xffff0000 == 0x4c060000 drop"));
    assert!(table.contains("meta mark & 0x0000ffff"));
    assert!(table.contains("policy drop"));
}

#[test]
fn arp_and_dhcp_allowances_are_narrow() {
    let table = table();
    assert!(table.contains("iifname . ether saddr . arp saddr ip vmap @arp4 accept"));
    assert!(table.contains("arp saddr ip != 0.0.0.0 drop"));
    assert!(table.contains("arp saddr ip 0.0.0.0 iifname . ether saddr vmap @macs accept"));
    assert!(table.contains(
        "udp sport 68 udp dport 67 ip daddr @gateway4 iifname . ether saddr vmap @macs accept"
    ));
    assert!(table.contains(
        "udp sport 68 udp dport 67 ip daddr 255.255.255.255 iifname . ether saddr vmap @macs accept"
    ));
    assert!(!table.contains("udp dport 67 accept"));
}

#[test]
fn ownership_and_label_checks_precede_protocol_allowances() {
    let table = table();
    let arp_lease = table
        .find("iifname . ether saddr . arp saddr ip vmap @arp4 accept")
        .unwrap();
    let arp_mismatch = table.find("arp saddr ip != 0.0.0.0 drop").unwrap();
    let advertisement = table.find("icmpv6 type nd-neighbor-advert drop").unwrap();
    let dad = table
        .find(
            "icmpv6 type nd-neighbor-solicit ip6 saddr :: iifname . ether saddr vmap @macs accept",
        )
        .unwrap();
    let solicitation = table.find("icmpv6 type nd-neighbor-solicit drop").unwrap();
    let router_solicitation = table
        .find("icmpv6 type nd-router-solicit iifname . ether saddr vmap @macs accept")
        .unwrap();
    assert!(table.find("iifname != @mac_bound drop").unwrap() < arp_lease);
    assert!(arp_lease < arp_mismatch);
    assert!(arp_mismatch < table.find("ether type arp drop").unwrap());
    assert!(advertisement < dad);
    assert!(advertisement < table.find("iifname @trusted accept").unwrap());
    assert!(dad < solicitation);
    assert!(solicitation < table.find("iifname @trusted accept").unwrap());
    assert!(solicitation < arp_lease);
    assert!(table.find("iifname @trusted accept").unwrap() < router_solicitation);

    let blue_drop = table
        .find("meta mark & 0xffff0000 == 0x4c060000 drop")
        .unwrap();
    let red_dhcp = table
        .find("oifname @red udp sport 67 udp dport 68 accept")
        .unwrap();
    let red_dns = table
        .find("oifname @red ip saddr @gateway4 udp sport 53 accept")
        .unwrap();
    assert!(blue_drop < red_dhcp);
    assert!(blue_drop < red_dns);
}
