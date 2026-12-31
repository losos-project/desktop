use super::*;

fn flatpak() -> Program {
    let text = r#"{
        "path": "/bin/flatpak",
        "options": ["--user", "--columns="],
        "free": ["list ...", "run *", "--version"],
        "asks": ["install ...", "run * ..."]
    }"#;
    serde_json::from_str(text).unwrap()
}

fn verdict(program: &Program, line: &str) -> Verdict {
    let words: Vec<_> = line.split_whitespace().map(str::to_owned).collect();
    program.verdict(&words)
}

#[test]
fn a_command_runs_asks_or_is_refused() {
    let flatpak = flatpak();
    assert_eq!(verdict(&flatpak, "list"), Verdict::Runs);
    assert_eq!(
        verdict(&flatpak, "--user list --columns=name"),
        Verdict::Runs
    );
    assert_eq!(verdict(&flatpak, "--version"), Verdict::Runs);
    assert_eq!(verdict(&flatpak, "run org.gimp.GIMP"), Verdict::Runs);
    assert_eq!(verdict(&flatpak, "run org.gimp.GIMP a.png"), Verdict::Asks);
    assert_eq!(verdict(&flatpak, "install org.gimp.GIMP"), Verdict::Asks);
    assert_eq!(
        verdict(&flatpak, "override org.gimp.GIMP"),
        Verdict::Refused
    );
    assert_eq!(verdict(&flatpak, ""), Verdict::Refused);
}

#[test]
fn an_option_nobody_listed_is_refused() {
    let flatpak = flatpak();
    for line in [
        "run --command=sh org.gimp.GIMP",
        "run --filesystem=host org.gimp.GIMP",
        "run org.gimp.GIMP --new",
        "list --columns",
        "--installation=x list",
        "install --from https://a.example/",
    ] {
        assert_eq!(verdict(&flatpak, line), Verdict::Refused, "{line}");
    }
}

#[test]
fn a_word_may_be_known_by_how_it_begins() {
    let open = Program {
        free: vec![Rule::from("https://*".to_owned())],
        asks: vec![Rule::from("*".to_owned())],
        ..Program::default()
    };
    assert_eq!(verdict(&open, "https://a.example/b"), Verdict::Runs);
    assert_eq!(verdict(&open, "file:///etc/passwd"), Verdict::Asks);
    assert_eq!(verdict(&open, "--help"), Verdict::Refused);
}

#[test]
fn anything_is_every_command() {
    let program = Program {
        asks: vec![Rule::from("anything".to_owned())],
        ..Program::default()
    };
    assert_eq!(verdict(&program, "set --force x"), Verdict::Asks);
    assert_eq!(verdict(&program, ""), Verdict::Asks);
}
