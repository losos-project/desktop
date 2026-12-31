use super::Exec;

impl Exec {
    fn split(line: &str) -> Vec<String> {
        Self::parse(line).map_or_default(|exec| exec.words(None))
    }
}

#[test]
fn a_line_is_split_and_loses_its_files() {
    assert_eq!(Exec::split("gimp-3.0 %U"), ["gimp-3.0"]);
    assert_eq!(
        Exec::split(r#""/opt/An App/run" --name="a \"b\"" 100%% "" --file=%f"#),
        ["/opt/An App/run", r#"--name=a "b""#, "100%", "", "--file="]
    );
    assert_eq!(
        Exec::split("env BAMF_DESKTOP_FILE_HINT=/x.desktop /snap/bin/code --new-window %F"),
        [
            "env",
            "BAMF_DESKTOP_FILE_HINT=/x.desktop",
            "/snap/bin/code",
            "--new-window"
        ]
    );
}

#[test]
fn a_file_goes_in_its_place_or_last() {
    let with = |line| Exec::parse(line).unwrap().words(Some("/home/a b.md"));
    assert_eq!(with("gimp %U"), ["gimp", "/home/a b.md"]);
    assert_eq!(
        with("app --file=%f -x"),
        ["app", "--file=/home/a b.md", "-x"]
    );
    assert_eq!(with("app -x"), ["app", "-x", "/home/a b.md"]);
}

#[test]
fn a_broken_line_starts_nothing() {
    for line in ["", "  ", r#""never closed"#, r#""ends\"#, "ends %"] {
        assert_eq!(Exec::parse(line), None, "{line}");
    }
}
