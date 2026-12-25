use std::io::Read;
use std::os::unix::net::UnixStream;

use super::portal::person_line;
use super::*;
use crate::{read_json, write_json, Person, Reply};

fn person() -> Person {
    Person {
        name: "alice".into(),
        uid: 1000,
        gid: 100,
        home: "/home/alice".into(),
        gecos: "Alice: B\nC".into(),
    }
}

#[test]
fn the_person_line_has_no_stray_separators() {
    assert_eq!(
        person_line(&person()),
        "alice:1000:100:Alice  B C:/home/alice\n"
    );
}

#[test]
fn a_persons_home_is_shared_by_their_name() {
    assert_eq!(
        Relay::shares(&person()).unwrap(),
        [
            "losos-portal-home@alice.socket",
            "losos-portal-media@alice.socket"
        ]
    );
    let elsewhere = Person {
        home: "/srv/alice".into(),
        ..person()
    };
    assert!(Relay::shares(&elsewhere).is_err());
}

#[test]
fn an_answered_caller_that_stays_holds_nothing() {
    let (mut stream, mut caller) = UnixStream::pair().unwrap();
    let (portal, mut machine) = UnixStream::pair().unwrap();
    let relay = Relay {
        config: Config {
            machine: "sys-portal".into(),
            idle: Duration::ZERO,
            boot: Duration::ZERO,
        },
        grants: Grants::open(Path::new("/nonexistent")),
        busy: AtomicUsize::new(0),
        last: Mutex::new(Instant::now()),
        starting: Mutex::new(()),
    };
    write_json(&mut machine, &Reply::failed("no")).unwrap();
    relay
        .answer(&Caller::Host, &person(), "", portal, &mut stream)
        .unwrap();
    assert!(!read_json::<Reply>(&mut caller).unwrap().ok);
    // Both connections are over while the caller still holds its own.
    assert_eq!(caller.read(&mut [0]).unwrap(), 0);
    machine.read_to_end(&mut Vec::new()).unwrap();
}
