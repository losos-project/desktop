use super::*;

fn request(options: &str) -> Request {
    let line = format!("{options} com.example.App");
    let arguments: Vec<_> = line.split_whitespace().map(str::to_owned).collect();
    Request::parse(&arguments).unwrap()
}

/// An app that ships `files`, with `change` made to it by hand.
fn app(files: &[&str], change: &str) -> (tempfile::TempDir, Permissions) {
    let folder = tempfile::tempdir().unwrap();
    for file in files {
        let file = folder.path().join("files").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    let change = Permissions::new(format!("[Context]\n{change}\n"), vec![]);
    let permissions = Permissions::new("", vec![change]).at(folder.path());
    (folder, permissions)
}

#[test]
fn java_electron_and_firefox_are_known_by_their_files() {
    let may = |files: &[&str]| {
        let (_folder, permissions) = app(files, "");
        Jit::of(&permissions, &request("")) == Jit::Allowed
    };
    assert!(may(&["jre/lib/server/libjvm.so"]));
    assert!(may(&["extra/discord/v8_context_snapshot.bin"]));
    assert!(may(&["main/snapshot_blob.bin"]));
    assert!(may(&["thunderbird/libxul.so"]));
    assert!(!may(&["bin/app", "lib/libmonosgen-2.0.so"]));
    let qt = "resources/qtwebengine_resources.pak";
    assert!(!may(&["resources/v8_context_snapshot.bin", qt]));
    assert!(may(&["electron/v8_context_snapshot.bin", qt]));
}

#[test]
fn a_browser_is_known_by_its_entry_in_the_menu() {
    for (categories, browser) in [("Network;WebBrowser;", true), ("Network;Email;", false)] {
        let (folder, permissions) = app(&[], "");
        let entries = folder.path().join("export/share/applications");
        std::fs::create_dir_all(&entries).unwrap();
        let entry = format!("[Desktop Entry]\nName=Web\nCategories={categories}\n");
        std::fs::write(entries.join("com.example.App.desktop"), entry).unwrap();
        let jit = Jit::of(&permissions, &request(""));
        assert_eq!(jit == Jit::Allowed, browser, "{categories}");
    }
}

#[test]
fn the_persons_choice_wins() {
    let java: &[&str] = &["libjvm.so"];
    for (files, change, options, allowed) in [
        (&[][..], "features=jit;", "", true),
        (&[][..], "", "--allow=jit", true),
        (java, "features=!jit;", "", false),
        (java, "", "--disallow=jit", false),
        (java, "features=!devel;", "", true),
    ] {
        let (_folder, permissions) = app(files, change);
        let jit = Jit::of(&permissions, &request(options));
        assert_eq!(jit == Jit::Allowed, allowed, "{change} {options}");
    }
}

#[test]
fn an_exception_gives_it_and_the_person_still_decides() {
    for (change, allowed) in [("", true), ("features=!jit;", false)] {
        let exception = Permissions::new("[Context]\nfeatures=jit;\n", vec![]);
        let (_folder, permissions) = app(&["lib/libclrjit.so"], change);
        let jit = Jit::of(&permissions.with(Some(exception)), &request(""));
        assert_eq!(jit == Jit::Allowed, allowed, "{change}");
    }
}

#[test]
fn engines_are_told_and_the_apps_own_settings_are_kept() {
    let text = "[Environment]\nGALLIUM_DRIVER=llvmpipe\nNODE_OPTIONS=--no-warnings\n";
    let permissions = Permissions::new(text, vec![]);
    assert_eq!(Jit::Allowed.options(&permissions), ["--allow=jit"]);
    let options = Jit::Refused.options(&permissions);
    let has = |option: &str| options.iter().any(|o| o == option);
    assert!(has("--disallow=jit") && has("--env=ORC_CODE=backup"));
    assert!(has("--env=NODE_OPTIONS=--no-warnings --jitless"));
    assert!(!options.iter().any(|o| o.contains("GALLIUM_DRIVER")));
}
