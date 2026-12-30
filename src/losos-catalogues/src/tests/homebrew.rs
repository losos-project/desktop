use crate::homebrew::Homebrew;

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
    let ids: Vec<_> = found.iter().map(|(app, _)| app.id.as_str()).collect();
    assert_eq!(ids, ["one", "open@6"]);
    let (one, lead) = &found[0];
    assert_eq!((one.version.as_str(), one.checked), ("2.0", true));
    assert_eq!(
        (lead.url.as_str(), lead.sha256.as_str()),
        ("https://a/old", "bb")
    );
    assert_eq!(found[1].0.name, "Open (6)");
    assert!(!found[1].0.checked && found[1].1.sha256.is_empty());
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
    let ids: Vec<_> = found.iter().map(|(app, _)| app.id.as_str()).collect();
    assert_eq!(ids, ["editor", "office"]);
}
