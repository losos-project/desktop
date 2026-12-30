use super::*;
use crate::names::AppId;

struct Home {
    folder: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self { folder }
    }

    fn file(&self, path: &str) -> PathBuf {
        let path = self.folder.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "text").unwrap();
        path
    }

    fn places(&self) -> Places {
        let home = self.folder.path().canonicalize().unwrap();
        let app = AppId::parse("org.gimp.GIMP").unwrap();
        Places {
            downloads: home.join("Downloads"),
            apps: home.join(".var/app"),
            own: home.join(".var/app").join(app.as_str()),
        }
    }
}

#[test]
fn a_file_is_downloaded_by_where_it_is() {
    let home = Home::new();
    let downloaded = |path| home.places().downloaded(&home.file(path));
    assert!(downloaded("Downloads/a.png"));
    assert!(downloaded("Downloads/mail/b.png"));
    assert!(downloaded(".var/app/org.mozilla.Thunderbird/cache/c.png"));
    assert!(!downloaded(".var/app/org.gimp.GIMP/data/d.png"));
    assert!(!downloaded("Pictures/e.png"));
    assert!(!downloaded("Downloads of 2020/f.png"));
}

#[test]
fn a_link_is_what_it_leads_to_and_a_folder_is_none() {
    let home = Home::new();
    let file = home.file("Downloads/a.png");
    home.file("Pictures/b.png");
    let link = |to: &str| home.folder.path().join(to);
    std::os::unix::fs::symlink(&file, link("Pictures/a.png")).unwrap();
    std::os::unix::fs::symlink(link("Pictures/b.png"), link("Downloads/b.png")).unwrap();
    assert!(home.places().downloaded(&link("Pictures/a.png")));
    assert!(!home.places().downloaded(&link("Downloads/b.png")));
    assert!(!home.places().downloaded(&link("Downloads")));
    assert!(!home.places().downloaded(&link("Downloads/missing.png")));
}

#[test]
fn the_downloads_folder_is_the_persons() {
    let home = Path::new("/home/alice");
    let of = |dirs: &str| Places::downloads(home, dirs);
    assert_eq!(of(""), home.join("Downloads"));
    assert_eq!(
        of("XDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/Stiahnuté\"\n"),
        home.join("Stiahnuté")
    );
    assert_eq!(of("XDG_DOWNLOAD_DIR=\"/data/in\""), Path::new("/data/in"));
    for all in ["$HOME/", "$HOME", "/home", "/"] {
        let dirs = format!("XDG_DOWNLOAD_DIR=\"{all}\"");
        assert_eq!(of(&dirs), home.join("Downloads"), "{all}");
    }
}

#[test]
fn an_app_from_a_file_has_a_remote_nobody_lists() {
    let config = "[core]\nrepo_version=1\n\n[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\nxa.title=Flathub\n\n[remote \"gimp-origin\"]\nurl=\nxa.noenumerate=true\ngpg-verify=false\n\n[remote \"flatpark\"]\nxa.noenumerate=false\n";
    assert_eq!(Downloaded::unlisted(config), ["gimp-origin"]);
}
