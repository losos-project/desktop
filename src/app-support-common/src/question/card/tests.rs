//! Cards that a stand-in for `notify-send` waits for.

use std::{env, os::unix::fs::PermissionsExt as _, process, process::Child};

use super::*;

/// A folder with a `notify-send` that runs until it is stopped.
struct Asker(PathBuf);

impl Asker {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("card-{name}-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("notify-send");
        fs::write(&program, "#!/bin/sh\nread -r line\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Self(folder)
    }

    fn start(&self) -> Child {
        let program = self.0.join("notify-send");
        let child = Command::new(program).stdin(Stdio::piped()).spawn();
        child.unwrap()
    }

    fn card(&self, text: &str) -> Card {
        let file = self.0.join("card");
        fs::write(&file, text).unwrap();
        Card::at(file)
    }
}

impl Drop for Asker {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_file_says_who_asks_and_then_the_number() {
    let shown = |asker, number| Some(Shown { asker, number });
    assert_eq!(Shown::read("12\n"), shown(12, None));
    assert_eq!(Shown::read("12\n3\n"), shown(12, Some(3)));
    assert_eq!(Shown::read(""), None);
}

#[test]
fn a_card_the_desktop_never_shows_is_given_up() {
    let asker = Asker::new("never");
    let mut waits = asker.start();
    asker.card(&format!("{}\n", waits.id())).close();
    assert!(!waits.wait().unwrap().success());
}

#[test]
fn another_program_with_the_number_is_left_alone() {
    let asker = Asker::new("other");
    let own = process::id();
    let card = asker.card(&format!("{own}\n3\n"));
    assert_eq!(card.shown(), None);
    card.close();
}
