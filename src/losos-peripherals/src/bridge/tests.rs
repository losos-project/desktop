use std::io::Write as _;
use std::os::unix::fs::MetadataExt as _;

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("losos-bridge-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_socket_is_its_programs_alone() {
    let dir = folder("socket");
    let path = dir.join("disposable-4120");
    let mode = |user| {
        let (dir, port) = (dir.clone(), 1);
        drop(Bridge { dir, port, user }.listen(&path).unwrap());
        fs::metadata(&path).unwrap().mode() & 0o777
    };
    assert_eq!(mode(User::Root), 0o600);
    assert_eq!(mode(User::Person), 0o666);
    let nobody = User::Service("no such account".into());
    assert!(nobody.hold(&path).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_was_joined_ends_when_somebody_else_comes_to_the_front() {
    let mut held = Held {
        front: Some(1000),
        ..Held::default()
    };
    let (near, far) = UnixStream::pair().unwrap();
    let _joined = held.join(far);
    assert!(!held.turn_to(Some(1000)));
    (&near).write_all(b"hello").unwrap();
    assert!(held.turn_to(Some(1001)));
    assert!((&near).write_all(b"hello").is_err());
    // One that is over is forgotten.
    drop(held.join(UnixStream::pair().unwrap().0));
    let _still = held.join(UnixStream::pair().unwrap().0);
    assert_eq!(held.joined.len(), 1);
}

#[test]
fn a_bridge_says_whom_it_is_for() {
    let user = |text: &str| {
        let json = format!(r#"{{"dir": "/run/x", "port": 1{text}}}"#);
        serde_json::from_str::<Bridge>(&json).unwrap().user
    };
    assert_eq!(user(""), User::Root);
    assert_eq!(user(r#", "user": "person""#), User::Person);
    let cups = r#", "user": {"service": "cups"}"#;
    assert_eq!(user(cups), User::Service("cups".into()));
}

#[test]
fn an_account_is_known_by_its_name_and_by_its_connection() {
    assert_eq!(Account::named("root").unwrap().uid, 0);
    let unknown = Account::named("no such account").err().unwrap();
    assert_eq!(unknown.to_string(), "no account no such account");
    let (near, _far) = UnixStream::pair().unwrap();
    let own = fs::metadata("/proc/self").unwrap().uid();
    assert_eq!(Account::peer(&near).unwrap().uid, own);
}
