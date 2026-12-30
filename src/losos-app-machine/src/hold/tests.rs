use std::io::Read;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};

use super::*;

/// A person's runtime folder, and a shell that goes by the name of pasta.
/// Not `sleep`: Nix's looks at its name, and ends at once with this one.
struct Desk {
    _folder: tempfile::TempDir,
    person: Person,
    app: AppId,
    instance: Instance,
    pasta: Child,
}

impl Desk {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let person = Person {
            uid: 1000,
            gid: 1000,
            home: folder.path().join("home"),
            runtime: folder.path().join("run"),
        };
        let app = AppId::parse("org.gimp.GIMP").unwrap();
        let instance = Instance::create(&person, &app).unwrap();
        let shell = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|folder| folder.join("sh"))
            .find(|shell| shell.exists())
            .unwrap();
        // Its name is that of the link it was started by.
        let link = folder.path().join("passt.avx2");
        std::os::unix::fs::symlink(shell, &link).unwrap();
        // It waits for a line that never comes.
        let mut pasta = Command::new(link);
        pasta.args(["-c", "read _"]).stdin(Stdio::piped());
        let pasta = pasta.spawn().unwrap();
        Self {
            _folder: folder,
            person,
            app,
            instance,
            pasta,
        }
    }

    fn state(&self) -> char {
        let pid = Pid::from_child(&self.pasta);
        Pasta(pid).status().unwrap().1
    }

    fn comes_to(&self, stopped: bool) -> bool {
        (0..500).any(|_| {
            thread::sleep(Duration::from_millis(10));
            (self.state() == 'T') == stopped
        })
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = self.pasta.kill();
        let _ = self.pasta.wait();
    }
}

#[test]
fn the_app_starts_with_its_network_held_and_gets_it_when_shown() {
    let desk = Desk::new();
    let hold = Hold::new(&desk.person, &desk.app, &desk.instance).unwrap();
    let kept = hold.keep(true, None);
    let mut start = UnixStream::connect(desk.instance.socket(Port::Start)).unwrap();
    std::fs::write(desk.instance.pasta(), format!("{}\n", desk.pasta.id())).unwrap();
    assert_eq!(start.read(&mut [0]).unwrap(), 0);
    assert_eq!(desk.state(), 'T');
    let waiting = desk.person.waiting(&desk.app);
    UnixStream::connect(&waiting).unwrap();
    assert!(desk.comes_to(false));
    assert!(!waiting.exists());
    drop(kept);
}

#[test]
fn an_app_that_ends_unseen_leaves_nothing_held() {
    let desk = Desk::new();
    let hold = Hold::new(&desk.person, &desk.app, &desk.instance).unwrap();
    std::fs::write(desk.instance.pasta(), format!("{}\n", desk.pasta.id())).unwrap();
    let kept = hold.keep(true, None);
    assert!(desk.comes_to(true));
    drop(kept);
    assert!(desk.comes_to(false));
    assert!(!desk.person.waiting(&desk.app).exists());
}

#[test]
fn a_launcher_that_was_killed_leaves_nothing_held() {
    let desk = Desk::new();
    let hold = Hold::new(&desk.person, &desk.app, &desk.instance).unwrap();
    std::fs::write(desk.instance.pasta(), format!("{}\n", desk.pasta.id())).unwrap();
    // As a kill has it: nothing is dropped.
    std::mem::forget(hold.keep(true, None));
    assert!(desk.comes_to(true));
    Kept::left_by(&desk.person, &desk.app, std::process::id());
    assert!(desk.comes_to(false));
    assert!(!desk.person.waiting(&desk.app).exists());
}
