use crate::{app::App, homebrew::Homebrew, source::Source};

#[test]
fn casks_are_read_for_the_guests_macos() {
    let json = br#"[
        {"token":"one","name":["One"],"url":"https://a/new","version":"2.0,77","sha256":"aa",
         "artifacts":[{"app":["One.app"]}],
         "variations":{"sequoia":{"url":"https://a/old","sha256":"bb"}}},
        {"token":"open@6","name":["Open"],"url":"https://a/open","version":"latest",
         "sha256":"no_check","artifacts":[{"app":["Open.app"]}]},
        {"token":"plain","name":["Plain"],"url":"http://a/plain","version":"1",
         "sha256":"cc","artifacts":[{"app":["Plain.app"]}]},
        {"token":"font-a","name":["A"],"url":"https://a/f","version":"1","sha256":"dd",
         "artifacts":[{"font":["A.ttf"]}]},
        {"token":"gone","name":["Gone"],"url":"https://a/g","version":"1","sha256":"ee",
         "disabled":true,"artifacts":[{"app":["Gone.app"]}]}]"#;
    let found = Homebrew::listing(json).unwrap();
    let ids: Vec<_> = found.iter().map(|(app, _)| app.id()).collect();
    assert_eq!(ids, ["one", "open@6"]);
    let shown = |app: &App| App::catalogue(Source::Homebrew, std::slice::from_ref(app));
    let (one, lead) = &found[0];
    let one = shown(one);
    assert!(one.contains("<release version=\"2.0\"/>"), "{one}");
    assert!(!one.contains("losos::unchecked"));
    assert_eq!(lead.part().url(), "https://a/old");
    assert_eq!(lead.sha256(), "bb");
    let (open, lead) = &found[1];
    let open = shown(open);
    assert!(open.contains("<name>Open (6)</name>"), "{open}");
    assert!(open.contains("losos::unchecked") && lead.sha256().is_empty());
}

#[test]
fn casks_without_a_window_and_older_versions_are_left_out() {
    let cask = |token: &str, name: &str, desc: &str, artifact: &str| {
        format!(
            r#"{{"token":"{token}","name":["{name}"],"desc":"{desc}","url":"https://a/{token}",
                "version":"1","sha256":"aa","artifacts":[{{"{artifact}":["x"]}}]}}"#
        )
    };
    let json = [
        cask("editor@beta", "Editor", "Text editor", "app"),
        cask("editor", "Editor", "Text editor", "app"),
        cask(
            "temurin",
            "Temurin",
            "JDK from the Eclipse Foundation",
            "pkg",
        ),
        cask("printer", "Printer", "Driver for printers", "pkg"),
        cask("office", "Office", "Office suite", "pkg"),
        cask("tool", "Tool", "Command-line tool", "binary"),
    ];
    let json = format!("[{}]", json.join(","));
    let found = Homebrew::listing(json.as_bytes()).unwrap();
    let ids: Vec<_> = found.iter().map(|(app, _)| app.id()).collect();
    assert_eq!(ids, ["editor", "office"]);
}
