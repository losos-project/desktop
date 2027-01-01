//! Tor's answers, as its control socket gives them.

use std::io::{self, Read, Write};

use losos_tor_status::Bootstrap;

/// A Tor that takes what it is asked and answers once.
struct Tor<'a> {
    asked: &'a mut Vec<u8>,
    answer: &'a [u8],
}

impl Read for Tor<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.answer.read(into)
    }
}

impl Write for Tor<'_> {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.asked.write(from)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn says_how_far_tor_is() {
    let mut asked = Vec::new();
    let answer = Bootstrap::ask(Tor {
        asked: &mut asked,
        answer: b"250 OK\r\n250-status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=50 \
                  TAG=loading_descriptors SUMMARY=\"Loading relay descriptors\"\r\n250 OK\r\n\
                  250 closing connection\r\n",
    })
    .unwrap();
    assert!(asked.starts_with(b"AUTHENTICATE\r\n"));
    assert!(asked.ends_with(b"QUIT\r\n"));
    assert_eq!(
        Bootstrap::read(&answer).unwrap().to_string(),
        "tor-progress=50\ntor-step=loading_descriptors\n"
    );
}

#[test]
fn says_why_tor_is_stuck_and_not_at_which_relay() {
    let answer = "250 OK\r\n250-status/bootstrap-phase=WARN BOOTSTRAP PROGRESS=5 TAG=conn \
                  SUMMARY=\"Connecting to a relay\" WARNING=\"No route REASON=x\" \
                  REASON=NOROUTE COUNT=11 RECOMMENDATION=warn \
                  HOSTID=\"0011223344556677889900112233445566778899\" \
                  HOSTADDR=\"192.0.2.7:443\"\r\n250 OK\r\n";
    assert_eq!(
        Bootstrap::read(answer).unwrap().to_string(),
        "tor-progress=5\ntor-step=conn\ntor-problem=NOROUTE\n"
    );
}

#[test]
fn says_nothing_it_was_not_told() {
    assert_eq!(Bootstrap::read("514 Authentication required.\r\n"), None);
    assert_eq!(Bootstrap::read(""), None);
}
