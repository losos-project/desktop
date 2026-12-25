//! The address a connection was meant for, asked of a real firewall. It needs
//! root, nft and a network namespace of its own, so it only runs when asked:
//!
//!     unshare -n sh -c 'ip link set lo up && cargo test -- --ignored'

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::Command;

use losos_edge_chain::original_dst;

/// Has nft's `family` send what is meant for `meant_for` to a listener on
/// `listen`, and checks that the listener is still told `meant_for`.
fn keeps_its_first_address(family: &str, listen: &str, meant_for: &str) {
    let listener = TcpListener::bind(listen).unwrap();
    let port = listener.local_addr().unwrap().port();
    let rules = format!(
        "add table {family} redirect_test
         add chain {family} redirect_test out {{ type nat hook output priority -100; }}
         add rule {family} redirect_test out tcp dport 443 redirect to :{port}"
    );
    let nft = Command::new("nft").arg(rules).status().unwrap();
    assert!(nft.success());

    let meant_for: SocketAddr = meant_for.parse().unwrap();
    let _client = TcpStream::connect(meant_for).unwrap();
    let (stream, _) = listener.accept().unwrap();
    assert_eq!(stream.local_addr().unwrap().port(), port);
    assert_eq!(original_dst(&stream).unwrap(), meant_for);
}

#[test]
#[ignore = "needs root, nft and a network namespace of its own"]
fn a_redirected_ipv4_connection_keeps_its_first_address() {
    keeps_its_first_address("ip", "127.0.0.1:0", "127.0.0.2:443");
}

#[test]
#[ignore = "needs root, nft and a network namespace of its own"]
fn a_redirected_ipv6_connection_keeps_its_first_address() {
    keeps_its_first_address("ip6", "[::1]:0", "[::1]:443");
}
