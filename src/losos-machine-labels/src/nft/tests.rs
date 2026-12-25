use std::io::Write;
use std::process::{Command, Stdio};

use super::changes::{arp_bindings, arp_owners, forget, mac_bindings, started, stopped};
use super::listing::{gateways, named, port_macs};
use super::table;
use crate::domain::{Group, Machine};

#[test]
fn a_red_machine_is_not_trusted() {
    let red = Machine {
        group: Group::Untrusted,
        ports: vec!["vnet1".into()],
        macs: vec![("52:54:00:00:00:01".into(), "vnet1".into())],
    };
    let script = started(&red);
    assert!(script.contains("add element bridge losos-machine-labels red { \"vnet1\" }"));
    assert!(!script.contains("add element bridge losos-machine-labels trusted"));
    assert!(script.contains("macs { \"vnet1\" . 52:54:00:00:00:01 : accept }"));
    assert!(script.contains("mac_bound { \"vnet1\" }"));
    // Whatever the port was in before goes first.
    assert!(script.find("destroy element").unwrap() < script.find("add element").unwrap());

    let blue = Machine {
        group: Group::Label("blue"),
        ports: vec!["vnet2".into()],
        macs: vec![],
    };
    let script = started(&blue);
    assert!(script.contains("blue { \"vnet2\" }"));
    assert!(script.contains("trusted { \"vnet2\" }"));
    assert!(!stopped(&blue).contains("add element"));
}

#[test]
fn reads_the_ports_the_table_names() {
    let listing = "table bridge losos-machine-labels {
\tset blue {
\t\ttype ifname
\t\telements = { \"vnet0\", \"lab-blue\",
\t\t\t     \"lab-blue2\" }
\t}
\tset red {
\t\ttype ifname
\t}
\tset gateway4 {
\t\ttype ipv4_addr
\t\telements = { 192.168.122.1 }
\t}
}
";
    assert_eq!(named(listing), ["vnet0", "lab-blue", "lab-blue2"]);
}

#[test]
fn reads_the_bridges_addresses() {
    let out = "4: virbr0    inet 192.168.122.1/24 brd 192.168.122.255 scope global virbr0\\       valid_lft forever preferred_lft forever\n\
                   4: virbr0    inet6 fe80::5054:ff:fe12:3456/64 scope link \\       valid_lft forever preferred_lft forever\n";
    let script = gateways(out);
    assert!(script.contains("gateway4 { 192.168.122.1 }"));
    assert!(script.contains("gateway6 { fe80::5054:ff:fe12:3456 }"));
    assert!(script.starts_with("flush set"));
}

/// The table, one machine in it and its parts in every element shape
/// the hook writes, is nft's to accept: nftables' parser has rejected
/// the forms used here before (#359's table did not parse at all).
/// Skipped where nft is not in the environment; the errors that come
/// only from being unprivileged to touch the kernel's tables are not
/// the parser's.
#[test]
fn nft_accepts_the_table_and_every_element_it_writes() {
    let have_nft = Command::new("nft")
        .args(["--version"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !have_nft {
        return;
    }
    let machine = Machine {
        group: Group::Label("blue"),
        ports: vec!["vnet1".into()],
        macs: vec![("52:54:00:00:00:01".into(), "vnet1".into())],
    };
    let leases = vec![(
        "52:54:00:00:00:01".to_string(),
        "192.168.122.11".parse().unwrap(),
    )];
    let mut script = table();
    script.push_str(&mac_bindings(&machine));
    script.push_str(&arp_bindings(&machine, &leases));
    script.push_str(&arp_owners(
        &machine
            .macs
            .iter()
            .map(|(mac, port)| (port.clone(), mac.clone()))
            .collect::<Vec<_>>(),
        &leases,
    ));
    let mut forgotten = String::new();
    forget(
        &mut forgotten,
        &machine.ports,
        &machine
            .macs
            .iter()
            .map(|(mac, port)| (port.clone(), mac.clone()))
            .collect::<Vec<_>>(),
    );
    script.push_str(&forgotten);
    let mut nft = Command::new("nft")
        .args(["-c", "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("nft is here and takes its script on stdin");
    nft.stdin
        .take()
        .expect("stdin is piped")
        .write_all(script.as_bytes())
        .expect("nft reads its script");
    let output = nft.wait_with_output().expect("nft is waited for");
    let errors = String::from_utf8_lossy(&output.stderr);
    // The only complaint an unprivileged `nft -c` may make is its
    // cache against the kernel's tables; everything else is the
    // parser's, and the table must parse wherever the hook runs it.
    let rejected: Vec<&str> = errors
        .lines()
        .filter(|line| !line.contains("cache initialization"))
        .filter(|line| !line.starts_with("netlink:"))
        .collect();
    assert!(rejected.is_empty(), "nft rejected the table:\n{errors}");
}

#[test]
fn binds_live_dhcp_addresses_to_their_ports() {
    let ports = port_macs(
        "map macs {\n type ifname . ether_addr : verdict\n elements = { \"vnet0\" . 52:54:00:00:00:01 : accept }\n}",
    );
    assert_eq!(ports, [("vnet0".into(), "52:54:00:00:00:01".into())]);
    let leases = [
        ("52:54:00:00:00:01".into(), [192, 168, 122, 11].into()),
        ("52:54:00:00:00:02".into(), [192, 168, 122, 12].into()),
    ];
    let script = arp_owners(&ports, &leases);
    assert!(script.contains("flush map bridge losos-machine-labels arp4"));
    assert!(script.contains("\"vnet0\" . 52:54:00:00:00:01 . 192.168.122.11 : accept"));
    assert!(!script.contains("192.168.122.12"));
}
