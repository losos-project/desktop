//! `serve` on the sockets systemd passes as descriptors 3 and 4.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

/// A query for `a.lan`, which only the local network could answer. There is
/// no server to ask here, so the answer is a failure at once.
const QUERY: &[u8] = b"\x12\x34\x01\x00\0\x01\0\0\0\0\0\0\x01a\x03lan\0\0\x01\0\x01";

/// The forwarder, started as `losos-adblock.socket` starts it.
struct Forwarder {
    child: Child,
    folder: PathBuf,
    udp: SocketAddr,
    tcp: SocketAddr,
}

impl Forwarder {
    fn start() -> Forwarder {
        let folder = std::env::temp_dir().join(format!("losos-adblock-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let (udp_address, tcp_address) = (udp.local_addr().unwrap(), tcp.local_addr().unwrap());
        // The shell's PID is the forwarder's, which LISTEN_PID has to name.
        let child = Command::new("/bin/sh")
            .arg("-c")
            .arg("LISTEN_PID=$$ LISTEN_FDS=2 exec \"$0\" --config \"$1\" --state \"$1\" serve 3<&0 4<&1 0</dev/null 1>&2")
            .arg(env!("CARGO_BIN_EXE_losos-adblock"))
            .arg(&folder)
            .stdin(OwnedFd::from(udp))
            .stdout(OwnedFd::from(tcp))
            .spawn()
            .unwrap();
        Forwarder {
            child,
            folder,
            udp: udp_address,
            tcp: tcp_address,
        }
    }
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn answers_on_both_sockets_systemd_passed() {
    let forwarder = Forwarder::start();
    let patience = Some(Duration::from_secs(20));

    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    client.set_read_timeout(patience).unwrap();
    client.send_to(QUERY, forwarder.udp).unwrap();
    let mut answer = [0; 512];
    let (length, from) = client.recv_from(&mut answer).unwrap();
    assert!(length >= QUERY.len());
    assert_eq!((&answer[..2], from), (&QUERY[..2], forwarder.udp));

    let mut client = TcpStream::connect(forwarder.tcp).unwrap();
    client.set_read_timeout(patience).unwrap();
    let length = u16::try_from(QUERY.len()).unwrap().to_be_bytes();
    client.write_all(&[&length, QUERY].concat()).unwrap();
    let mut start = [0; 4];
    client.read_exact(&mut start).unwrap();
    assert_eq!(start[2..], QUERY[..2]);
}

#[test]
fn takes_no_sockets_meant_for_another_process() {
    let output = Command::new(env!("CARGO_BIN_EXE_losos-adblock"))
        .arg("serve")
        .env("LISTEN_PID", "1")
        .env("LISTEN_FDS", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
}
