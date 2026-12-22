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
fn only_people_signed_in_get_through() {
    let (near, _far) = UnixStream::pair().unwrap();
    let me = User::peer(&near).unwrap();
    let runtime = folder("runtime");
    assert!(!User::signed_in(&runtime, me));
    fs::create_dir(runtime.join(me.to_string())).unwrap();
    // A system account has no business here even with a folder.
    assert_eq!(User::signed_in(&runtime, me), me >= User::FIRST_PERSON);
    // Another's folder does not count for them when it is not theirs.
    let other = me + User::FIRST_PERSON;
    fs::create_dir(runtime.join(other.to_string())).unwrap();
    assert!(!User::signed_in(&runtime, other));
    fs::remove_dir_all(&runtime).unwrap();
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
