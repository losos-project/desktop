use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::{Entry, Plan};
use crate::app::{AppId, Installations};
use crate::home::Home;

/// A person with some folders, and one app.
struct Person(TempDir);

impl Person {
    fn new(filesystems: &str) -> Self {
        let person = Self(TempDir::new().unwrap());
        for folder in [
            "Music/old",
            "Bilder",
            "Projects",
            ".ssh",
            ".config",
            "Desktop",
        ] {
            fs::create_dir_all(person.home().join(folder)).unwrap();
        }
        let dirs = "# mine\nXDG_MUSIC_DIR=\"$HOME/Music\"\nXDG_PICTURES_DIR=\"$HOME/Bilder/\"\n\
                    XDG_VIDEOS_DIR=\"$HOME/\"\nXDG_PUBLICSHARE_DIR=\"$HOME/Shared\"\n";
        person.write("home/.config/user-dirs.dirs", dirs);
        let metadata =
            format!("[Application]\nname=org.x.App\n[Context]\nfilesystems={filesystems}\n");
        person.write("computer/app/org.x.App/current/active/metadata", &metadata);
        person
    }

    fn home(&self) -> std::path::PathBuf {
        self.0.path().join("home")
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn installed(&self) -> Installations {
        let at = |name| self.0.path().join(name);
        Installations {
            person: at("person"),
            computer: at("computer"),
        }
    }

    fn plan(&self) -> Plan {
        let app = AppId::new("org.x.App".as_ref()).unwrap();
        let home = Home::new(self.home(), &self.home().join(".config"));
        Plan::of(&app, &self.installed(), &home).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let names = self.plan().names(Path::new(""));
        names
            .into_iter()
            .map(|name| name.into_string().unwrap())
            .collect()
    }
}

#[test]
fn the_whole_home_is_every_folder_that_is_not_hidden() {
    for all in ["home", "host", "~", "xdg-config/gtk-3.0:ro;host;/tmp"] {
        assert_eq!(
            Person::new(all).names(),
            ["Bilder", "Desktop", "Music", "Projects"],
            "{all}"
        );
    }
}

#[test]
fn each_permission_is_its_own_folder() {
    let person = Person::new("xdg-music:ro;xdg-pictures;~/Projects:create;xdg-run/x;/etc;");
    assert_eq!(person.names(), ["Bilder", "Music", "Projects"]);
    let plan = person.plan();
    let entry = |at: &str| plan.entry(Path::new(at));
    assert_eq!(entry("Music"), Some(Entry::Folder { read_only: true }));
    assert_eq!(entry("Bilder"), Some(Entry::Folder { read_only: false }));
    assert_eq!(entry("Desktop"), None);
    assert_eq!(entry("Music/old"), None);
}

#[test]
fn hidden_and_missing_folders_are_not_there() {
    let hidden = "~/.ssh;xdg-config;~/Music/../.ssh;~/..;xdg-videos;xdg-public-share;~/Nothing";
    assert_eq!(Person::new(hidden).names(), [""; 0]);
    assert_eq!(Person::new("").names(), [""; 0]);
}

#[test]
fn a_folder_in_a_folder_has_only_the_way_to_it() {
    let person = Person::new("xdg-music/old");
    let plan = person.plan();
    assert_eq!(plan.entry(Path::new("Music")), Some(Entry::Way));
    assert_eq!(plan.names(Path::new("Music")), ["old"]);
    assert_eq!(
        plan.entry(Path::new("Music/old")),
        Some(Entry::Folder { read_only: false })
    );
    let both = Person::new("xdg-music/old;xdg-music:ro");
    assert_eq!(
        both.plan().entry(Path::new("Music")),
        Some(Entry::Folder { read_only: true })
    );
}

#[test]
fn a_link_leads_nowhere_hidden() {
    let person = Person::new("home");
    std::os::unix::fs::symlink(".ssh", person.home().join("Shared")).unwrap();
    std::os::unix::fs::symlink("/", person.home().join("Computer")).unwrap();
    assert_eq!(person.names(), ["Bilder", "Desktop", "Music", "Projects"]);
}

#[test]
fn what_the_person_gave_or_took_needs_no_question() {
    let person = Person::new("home");
    person.write(
        "person/overrides/org.x.App",
        "[Context]\nfilesystems=xdg-music;\n",
    );
    assert_eq!(person.names(), ["Bilder", "Desktop", "Projects"]);
    person.write(
        "person/overrides/org.x.App",
        "[Context]\nfilesystems=!home;xdg-music;\n",
    );
    assert_eq!(person.names(), [""; 0]);
    person.write(
        "person/overrides/org.x.App",
        "[Context]\nfilesystems=host;\n",
    );
    assert_eq!(person.names(), [""; 0]);
    person.write(
        "person/overrides/org.x.App",
        "[Context]\nfilesystems=!host:reset;\n",
    );
    assert_eq!(person.names(), [""; 0]);
}

#[test]
fn an_id_is_a_plain_name() {
    for bad in ["", "..", ".x.y", "org/x", "org.x\n", "plain"] {
        assert!(AppId::new(bad.as_ref()).is_none(), "{bad}");
    }
}

#[test]
fn a_name_is_only_letters_and_signs() {
    let person = Person::new("");
    let app = AppId::new("org.x.App".as_ref()).unwrap();
    assert_eq!(person.installed().name(&app), None);
    let launcher =
        "computer/app/org.x.App/current/active/export/share/applications/org.x.App.desktop";
    person.write(
        launcher,
        "[Desktop Entry]\nName=My\u{202e} <b>App\nName[sk]=Iné\n",
    );
    assert_eq!(person.installed().name(&app).as_deref(), Some("My bApp"));
}
