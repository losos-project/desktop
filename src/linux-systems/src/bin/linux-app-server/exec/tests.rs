use super::Exec;

impl Exec {
    fn split(line: &str) -> Vec<String> {
        Self::parse(line).map_or_default(|exec| exec.0)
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
fn a_broken_line_starts_nothing() {
    for line in ["", "  ", r#""never closed"#, r#""ends\"#, "ends %"] {
        assert_eq!(Exec::parse(line), None, "{line}");
    }
}
