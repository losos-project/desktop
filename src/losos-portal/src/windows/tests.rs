use std::io::{Read, Write};
use std::os::unix::net::UnixListener;

use super::*;

fn person(name: &str) -> Option<Person> {
    (name != "gone").then(|| Person {
        name: name.to_owned(),
        uid: 1000,
        gid: 100,
        home: format!("/home/{name}").into(),
        gecos: String::new(),
    })
}

fn machine(owner: Option<&str>) -> Machine {
    Machine {
        name: "work".to_owned(),
        uuid: "6f0c2f0e-6a5b-4f0e-8a51-2b5d3f1c9a77".to_owned(),
        person: owner.map(str::to_owned),
        ..Machine::default()
    }
}

#[test]
fn a_persons_machine_shows_its_windows_to_nobody_else() {
    let shown = |owner, front: &str| {
        Window::person(&machine(owner), person, || person(front)).map(|p| p.name)
    };
    assert_eq!(shown(Some("bob"), "alice").as_deref(), Some("bob"));
    // Not even when there is no such person any more.
    assert_eq!(shown(Some("gone"), "alice"), None);
    assert_eq!(shown(None, "alice").as_deref(), Some("alice"));
    // The machine is nobody's, and nobody is in front.
    assert_eq!(shown(None, "gone"), None);
}

#[test]
fn a_window_reaches_the_desktop_and_ends_with_it() {
    let dir = std::env::temp_dir().join(format!("losos-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let client = dir.join("work.waypipe");
    assert!(Window::reach(&client, Duration::ZERO).is_err());

    let (mut app, guest) = UnixStream::pair().unwrap();
    let path = client.clone();
    let carried = thread::spawn(move || {
        // The desktop sees the machine a little later than its window comes.
        let desktop = Window::reach(&path, Duration::from_secs(5)).unwrap();
        let guest = guest.into();
        Window { guest }.join(&desktop).unwrap();
    });
    let (mut desktop, _) = UnixListener::bind(&client).unwrap().accept().unwrap();
    app.write_all(b"a window").unwrap();
    app.shutdown(Shutdown::Write).unwrap();
    let mut seen = String::new();
    desktop.read_to_string(&mut seen).unwrap();
    assert_eq!(seen, "a window");
    desktop.write_all(b"a click").unwrap();
    drop(desktop);
    seen.clear();
    app.read_to_string(&mut seen).unwrap();
    assert_eq!(seen, "a click");
    carried.join().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
