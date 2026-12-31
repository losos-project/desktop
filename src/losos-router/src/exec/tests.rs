use super::*;

fn with(line: &str) -> Vec<String> {
    let exec = Exec::with(line, Path::new("/home/a/My notes.md"));
    exec.map_or_else(Vec::new, |exec| exec.words().to_vec())
}

#[test]
fn the_file_goes_in_its_place() {
    assert_eq!(with("gimp %U"), ["gimp", "file:///home/a/My%20notes.md"]);
    assert_eq!(
        with("flatpak run --file-forwarding org.a.B @@ %f @@"),
        [
            "flatpak",
            "run",
            "--file-forwarding",
            "org.a.B",
            "@@",
            "/home/a/My notes.md",
            "@@"
        ]
    );
    assert_eq!(
        with(r#""a b" --x=100%%"#),
        ["a b", "--x=100%", "/home/a/My notes.md"]
    );
    assert_eq!(with(r#""never closed %f"#), [""; 0]);
}

#[test]
fn a_file_s_url_is_its_path_again() {
    let path = "/home/a/Žltý 100%.md";
    assert_eq!(Exec::path(&Exec::address(path)).as_deref(), Some(path));
    assert_eq!(Exec::path("file://localhost/a").as_deref(), Some("/a"));
    assert_eq!(Exec::path("a b%20").as_deref(), Some("a b%20"));
    assert_eq!(Exec::path("file:///a%2"), None);
}
