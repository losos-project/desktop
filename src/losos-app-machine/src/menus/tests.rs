use super::*;

/// An app with Firefox's engine that says `about` of itself.
fn app(about: &str) -> (tempfile::TempDir, Option<Menus>) {
    let location = tempfile::tempdir().unwrap();
    let engine = location.path().join("files/lib/wolf");
    std::fs::create_dir_all(&engine).unwrap();
    std::fs::write(engine.join("libxul.so"), "").unwrap();
    std::fs::write(engine.join("application.ini"), about).unwrap();
    let menus = Menus::of(location.path());
    (location, menus)
}

#[test]
fn the_settings_are_in_the_folder_the_app_is_called() {
    let (location, menus) = app("; Not used.\n[App]\nVendor=Mozilla\nName=LibreWolf\n");
    let menus = menus.unwrap();
    let settings = location.path().join("files/etc/librewolf");
    assert_eq!(menus.settings(), settings);
    for (theirs, folders) in [
        ("", "/app/etc/librewolf/lib"),
        (
            "[Environment]\nLD_LIBRARY_PATH=/app/lib/own\n",
            "/app/lib/own:/app/etc/librewolf/lib",
        ),
    ] {
        let option = menus.option(&Permissions::new(theirs, vec![]));
        assert_eq!(option, format!("--env=LD_LIBRARY_PATH={folders}"));
    }
}

#[test]
fn a_name_that_leads_elsewhere_is_none() {
    for about in ["", "Name=\n", "Name=../../home\n", "Name=a:/home\n"] {
        assert_eq!(app(about).1, None, "{about}");
    }
}

#[test]
fn other_apps_keep_their_menus() {
    let location = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(location.path().join("files")).unwrap();
    std::fs::write(location.path().join("files/libjvm.so"), "").unwrap();
    std::fs::write(location.path().join("files/application.ini"), "Name=App\n").unwrap();
    assert_eq!(Menus::of(location.path()), None);
}
