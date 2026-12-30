use std::{net::UdpSocket, path::Path, time::Duration};

use super::Computer;

/// What a resolver that answers with `flags` makes of the check.
fn checked(tun: &str, flags: u8) -> Result<(), String> {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    let resolver = server.local_addr().unwrap().to_string();
    let answers = std::thread::spawn(move || {
        server.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut asked = [0; 512];
        let (length, from) = server.recv_from(&mut asked)?;
        asked[3] = flags;
        server.send_to(&asked[..length], from)
    });
    let tun = Path::new(tun);
    let resolver = &resolver;
    let checked = Computer { tun, resolver }.check();
    drop(answers.join());
    checked.map_err(|error| error.to_string())
}

#[test]
fn apps_need_a_network() {
    assert_eq!(checked("/dev/null", 0x80), Ok(()));
    let error = checked("/dev/null", 0x82).unwrap_err();
    assert!(error.starts_with("no name is found"), "{error}");
    let error = checked("/proc/self/environ", 0x80).unwrap_err();
    assert!(error.starts_with("not every account"), "{error}");
}
