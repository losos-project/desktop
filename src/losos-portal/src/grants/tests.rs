use super::*;
use zvariant::{OwnedValue, Value};

/// A folder of its own for one test's files, gone when the test ends.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let dir = format!("losos-portal-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }
    fn grants(&self) -> Grants {
        Grants::open(&self.0.join("grants.json"))
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn answer(status: u32, key: &str, value: Value) -> Body {
    let results = [(key.to_owned(), OwnedValue::try_from(value).unwrap())];
    crate::response_body(status, results.into()).unwrap()
}

fn picked(uris: &[&str]) -> Body {
    answer(0, "uris", Value::from(uris.to_vec()))
}

fn alice(machine: &str) -> Holder<'_> {
    let person = 1000;
    Holder { person, machine }
}

#[test]
fn a_machine_gets_only_what_was_picked_for_it() {
    let home = Home::new("picked");
    let grants = home.grants();
    let doc = Path::new("/home/a/Doc.odt");
    grants.grant(
        alice("work"),
        FILE_CHOOSER,
        &picked(&["file:///home/a/Doc.odt"]),
    );
    assert!(grants.allowed(alice("work"), doc, |a| a.read && a.write));
    assert!(!grants.allowed(alice("flatpak"), doc, |a| a.read));
    let key = Path::new("/home/a/.ssh/id_ed25519");
    assert!(!grants.allowed(alice("work"), key, |a| a.read));
}

#[test]
fn what_one_person_picked_is_not_the_next_ones() {
    let home = Home::new("people");
    let shared = Path::new("/srv/shared/plan.odt");
    let uri = crate::uri_from_path(shared);
    home.grants()
        .grant(alice("work"), FILE_CHOOSER, &picked(&[&uri]));
    // Read again from the file, as after a restart of the relay.
    let grants = home.grants();
    let bob = Holder {
        person: 1001,
        ..alice("work")
    };
    assert!(grants.allowed(alice("work"), shared, |a| a.write));
    assert!(!grants.allowed(bob, shared, |a| a.read));
}

#[test]
fn grants_that_name_nobody_are_dropped() {
    let home = Home::new("old");
    let old = r#"{"work":{"/home/a/x":{"read":true,"write":true}}}"#;
    std::fs::write(home.0.join("grants.json"), old).unwrap();
    assert!(!home
        .grants()
        .allowed(alice("work"), Path::new("/home/a/x"), |a| a.read));
}

#[test]
fn a_screenshot_is_only_read() {
    let home = Home::new("shot");
    let grants = home.grants();
    let shot = Path::new("/home/a/Pictures/s.png");
    let body = answer(0, "uri", Value::from("file:///home/a/Pictures/s.png"));
    grants.grant(alice("work"), SCREENSHOT, &body);
    assert!(grants.allowed(alice("work"), shot, |a| a.read));
    assert!(!grants.allowed(alice("work"), shot, |a| a.write));
}

#[test]
fn an_accounts_picture_is_only_read() {
    let home = Home::new("face");
    let grants = home.grants();
    let face = Path::new("/home/a/face.png");
    let body = answer(0, "image", Value::from("file:///home/a/face.png"));
    grants.grant(alice("work"), ACCOUNT, &body);
    assert!(grants.allowed(alice("work"), face, |a| a.read));
    assert!(!grants.allowed(alice("work"), face, |a| a.write));
}

#[test]
fn a_file_opened_read_only_is_only_read() {
    let home = Home::new("read-only");
    let grants = home.grants();
    let doc = Path::new("/home/a/Doc.odt");
    for (writable, written) in [(true, true), (false, false)] {
        let uris = Value::from(vec!["file:///home/a/Doc.odt"]);
        let results = [("uris", uris), ("writable", Value::from(writable))]
            .map(|(key, value)| (key.to_owned(), OwnedValue::try_from(value).unwrap()));
        let body = crate::response_body(0, results.into()).unwrap();
        grants.grant(alice("work"), FILE_CHOOSER, &body);
        assert!(grants.allowed(alice("work"), doc, |a| a.read));
        assert_eq!(grants.allowed(alice("work"), doc, |a| a.write), written);
    }
}

#[test]
fn a_cancelled_dialog_grants_nothing() {
    let home = Home::new("cancelled");
    let grants = home.grants();
    let body = answer(1, "uris", Value::from(vec!["file:///home/a/x"]));
    grants.grant(alice("work"), FILE_CHOOSER, &body);
    assert!(!grants.allowed(alice("work"), Path::new("/home/a/x"), |a| a.read));
}

#[test]
fn a_folder_counts_with_what_is_under_it() {
    let home = Home::new("folder");
    let project = home.0.join("project");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(home.0.join(".ssh")).unwrap();
    std::os::unix::fs::symlink(home.0.join(".ssh"), project.join("keys")).unwrap();
    let grants = home.grants();
    let agent = alice("agent-a");
    let uri = crate::uri_from_path(&project);
    grants.grant(agent, FILE_CHOOSER, &picked(&[&uri]));
    let write = |p: &Path| grants.allowed(agent, p, |a| a.write);
    assert!(write(&project.join("src/main.rs")));
    // New folders under it, too.
    assert!(write(&project.join("new/dir/file")));
    assert!(!write(&project.join("../.ssh/authorized_keys")));
    assert!(!write(&home.0.join(".ssh/authorized_keys")));
    // A link in the folder that leads out of it.
    assert!(!write(&project.join("keys/authorized_keys")));
    // Never the folder itself, to remove.
    assert!(grants.under_tree(agent, &project.join("src"), |a| a.write));
    assert!(!grants.under_tree(agent, &project, |a| a.write));
    // A file picked alone is not a folder.
    std::fs::write(home.0.join("note.txt"), "").unwrap();
    let note = crate::uri_from_path(&home.0.join("note.txt"));
    grants.grant(agent, FILE_CHOOSER, &picked(&[&note]));
    assert!(!write(&home.0.join("note.txt/x")));
}
