use super::*;

/// A person's folders in a temporary one.
struct Desktop(PathBuf);

impl Desktop {
    fn new(test: &str) -> Self {
        let name = format!("losos-router-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let own = Self(folder);
        own.write(
            "share/mime/subclasses",
            "text/markdown text/plain\napplication/docx application/zip\n",
        );
        own.app("share", "org.editor", "text/plain", "");
        own.app("share", "org.archiver", "application/zip", "");
        own.app("share", "org.office", "application/docx", "");
        let guest = "X-App-Windows-Guest=Ubuntu\n";
        own.app(
            "home/.local/share",
            "ubuntu.writer",
            "application/docx;text/markdown",
            guest,
        );
        own
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn app(&self, data: &str, id: &str, types: &str, more: &str) {
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={id}\nExec=x\nMimeType={types};\n{more}"
        );
        self.write(&format!("{data}/applications/{id}.desktop"), &text);
    }

    fn apps(&self, kind: &str) -> Vec<String> {
        let places = Places::within(&self.0);
        let (types, entries) = (Types::known(&places), Entries::installed(&places));
        let choices = Choices::made(&places);
        let apps = choices.apps(kind, &types, &entries);
        let ids = apps.iter().map(|app| app.id().trim_end_matches(".desktop"));
        ids.map(str::to_owned).collect()
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn apps_of_this_desktop_come_first_and_archivers_last() {
    let desktop = Desktop::new("order");
    assert_eq!(
        desktop.apps("application/docx"),
        ["org.office", "ubuntu.writer", "org.archiver"]
    );
    // Only Ubuntu's app says Markdown, and any text editor shows it.
    assert_eq!(
        desktop.apps("text/markdown"),
        ["ubuntu.writer", "org.editor"]
    );
    assert_eq!(desktop.apps("application/unheard-of"), [""; 0]);
}

#[test]
fn a_choice_is_kept_and_wins() {
    let desktop = Desktop::new("choice");
    desktop.write(
        "etc/mimeapps.list",
        "[Default Applications]\ntext/markdown=org.editor.desktop\n",
    );
    assert_eq!(
        desktop.apps("text/markdown"),
        ["org.editor", "ubuntu.writer"]
    );
    // A choice of an app that does not open such files counts for nothing.
    desktop.write(
        "share/applications/mimeapps.list",
        "[Default Applications]\napplication/docx=org.editor.desktop\n",
    );
    assert_eq!(desktop.apps("application/docx")[0], "org.office");
    let places = Places::within(&desktop.0);
    Choices::choose(&places, "application/docx", "ubuntu.writer.desktop").unwrap();
    assert_eq!(desktop.apps("application/docx")[0], "ubuntu.writer");
    desktop.write(
        "home/.config/mimeapps.list",
        "[Removed Associations]\napplication/docx=org.archiver.desktop;\n",
    );
    assert_eq!(
        desktop.apps("application/docx"),
        ["org.office", "ubuntu.writer"]
    );
}

#[test]
fn the_rest_of_a_list_stays_as_it_was() {
    let list = "[Added Associations]\na/b=x.desktop\n\n[Default Applications]\nc/d=y.desktop\na/b=z.desktop\n";
    assert_eq!(
        Choices::with(list, "a/b", "new.desktop"),
        "[Added Associations]\na/b=x.desktop\n\n[Default Applications]\na/b=new.desktop\nc/d=y.desktop\n"
    );
    assert_eq!(
        Choices::with("", "a/b", "new.desktop"),
        "[Default Applications]\na/b=new.desktop\n"
    );
}
