//! The encryption, over a socket pair of its own.

use std::io::{self, Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use app_windows_protocol::secure::Keys;
use app_windows_protocol::{read, write, Hello, Message, VERSION};

fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    (near, listener.accept().unwrap().0)
}

/// Both ends' keys, or how each of them failed.
fn meet(near: &str, far: &str) -> [io::Result<(Keys, TcpStream)>; 2] {
    let (mut a, mut b) = pair();
    let far = far.to_owned();
    let answer = thread::spawn(move || Keys::answer(&mut b, &far).map(|k| (k, b)));
    [
        Keys::call(&mut a, near).map(|k| (k, a)),
        answer.join().unwrap(),
    ]
}

#[test]
fn messages_cross_both_ways() {
    let [a, b] = meet("token", "token").map(Result::unwrap);
    let hello = Message::Hello(Hello { version: VERSION });
    write(&mut a.0.writer(&a.1), &hello).unwrap();
    assert_eq!(read(&mut b.0.reader(&b.1)).unwrap(), hello);
    write(&mut b.0.writer(&b.1), &Message::ListApps).unwrap();
    assert_eq!(read(&mut a.0.reader(&a.1)).unwrap(), Message::ListApps);
}

#[test]
fn another_token_opens_nothing() {
    let [a, b] = meet("token", "tokem");
    assert!(a.is_err() && b.is_err());
}

#[test]
fn a_picture_longer_than_a_record_arrives_whole() {
    let [a, b] = meet("token", "token").map(Result::unwrap);
    let sent: Vec<u8> = (0..300_000_u32).map(|n| (n % 251) as u8).collect();
    let mut wire = Vec::new();
    a.0.writer(&mut wire).write_all(&sent).unwrap();
    let mut got = Vec::new();
    b.0.reader(Cursor::new(&wire))
        .read_to_end(&mut got)
        .unwrap();
    assert_eq!(got, sent);
}

#[test]
fn what_was_changed_on_the_way_is_refused() {
    let [a, b] = meet("token", "token").map(Result::unwrap);
    let mut wire = Vec::new();
    a.0.writer(&mut wire).write_all(b"clipboard text").unwrap();
    assert!(!wire.windows(9).any(|w| w == b"clipboard"));
    let opens = |wire: &[u8]| b.0.reader(Cursor::new(wire)).read_to_end(&mut Vec::new());
    assert!(opens(&wire).is_ok());
    // The same record a second time is not the next one.
    assert!(opens(&[wire.clone(), wire.clone()].concat()).is_err());
    assert!(opens(&wire[..wire.len() - 1]).is_err());
    *wire.last_mut().unwrap() ^= 1;
    assert!(opens(&wire).is_err());
}

#[test]
fn a_read_that_timed_out_goes_on_where_it_stopped() {
    let [a, b] = meet("token", "token").map(Result::unwrap);
    let mut wire = Vec::new();
    a.0.writer(&mut wire).write_all(b"slowly").unwrap();
    let wait = Some(Duration::from_millis(20));
    b.1.set_read_timeout(wait).unwrap();
    let mut reader = b.0.reader(&b.1);
    let mut got = [0; 6];
    (&a.1).write_all(&wire[..7]).unwrap();
    assert!(reader.read(&mut got).is_err());
    (&a.1).write_all(&wire[7..]).unwrap();
    assert_eq!(reader.read(&mut got).unwrap(), 6);
    assert_eq!(&got, b"slowly");
}
