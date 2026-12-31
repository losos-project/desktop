use std::{fs, path::Path};

use crate::{
    app::{App, Detail},
    apple::AppleStore,
    command::Command,
    guest::Guest,
    scratch::Scratch,
    sniff::Sniff,
    source::Source,
    words::Words,
};

#[test]
fn a_catalogue_escapes_what_a_store_sent() {
    let app = App::new("a.b", "Cut & <paste>").with([
        Detail::Description("One\n\nTwo \"2\"\u{1}".into()),
        Detail::Price("3,99 €".into()),
    ]);
    let xml = App::catalogue(Source::Play, &[app]);
    assert!(xml.contains("<id>play/a.b</id>"), "{xml}");
    assert!(xml.contains("<name>Cut &amp; &lt;paste&gt;</name>"));
    assert!(xml.contains("<value key=\"losos::platform\">android</value>"));
    assert!(xml.contains("<value key=\"losos::price\">3,99 €</value>"));
    assert!(!xml.contains('\u{1}'));
}

#[test]
fn a_name_cannot_be_an_option_or_a_path() {
    assert!(Source::Play.names("org.mozilla.firefox"));
    assert!(Source::Winget.names("Notepad++.Notepad++"));
    assert!(Source::Homebrew.names("firefox@beta"));
    assert!(Source::MacStore.names("1289583905"));
    for bad in ["", "-r", "../a", "a/b", "a;b", "a b", "a&b"] {
        for source in Source::listed().into_iter().chain(Source::asked()) {
            assert!(!source.names(bad), "{bad} in {}", source.title());
        }
    }
    let args = ["install", "play", "a;b"].map(String::from);
    assert!(Command::parse(&args).is_none());
}

#[test]
fn a_file_is_named_by_what_is_in_it() {
    let scratch = Scratch::new("test-sniff").unwrap();
    let ending = |bytes: &[u8], url: &str| {
        let file = scratch.path("file");
        fs::write(&file, bytes).unwrap();
        Sniff::ending(Path::new(&file), url)
    };
    assert_eq!(ending(b"MZ______", "https://a/get?os=win"), "exe");
    assert_eq!(ending(b"xar!____", "https://a/b.dmg"), "pkg");
    assert_eq!(ending(b"PK______", "https://a/latest"), "zip");
    assert_eq!(ending(b"PK______", "https://a/b.msix?x=1"), "msix");
    let mut image = vec![0; 1024];
    image[512..516].copy_from_slice(b"koly");
    assert_eq!(ending(&image, "https://a/2.0"), "dmg");
}

#[test]
fn html_becomes_text() {
    let plain = Words::of("One<br>two &amp; three<script>x</script>").plain();
    assert!(
        plain.contains("two & three") && !plain.contains('<'),
        "{plain}"
    );
}

#[test]
fn apple_apps_say_what_is_wrong_with_them() {
    let json = br#"{"results":[
        {"trackId":1,"trackName":"Both","supportedDevices":["iPhone5s-iPhone5s","Watch4-Watch4"]},
        {"trackId":2,"trackName":"Phone","supportedDevices":["iPhone5s-iPhone5s"]}]}"#;
    let watch = AppleStore::read(Source::WatchStore, json).unwrap();
    assert_eq!(watch.iter().map(App::id).collect::<Vec<_>>(), ["1"]);
    let phone = AppleStore::read(Source::IphoneStore, json).unwrap();
    assert_eq!(phone.len(), 2);
    for app in phone {
        let xml = App::catalogue(Source::IphoneStore, &[app]);
        assert!(xml.contains("<value key=\"losos::problem\">Apple encrypts"));
        assert!(!xml.contains("losos::icon"), "{xml}");
    }
}

#[test]
fn a_location_is_a_property_list() {
    let file = Guest::location("macappstore://apps.apple.com/app/id1");
    assert!(file.contains("<string>macappstore://apps.apple.com/app/id1</string>"));
}

#[test]
fn a_refusal_is_told_in_androids_words() {
    let errors = "Performing Streamed Install\n\
        adb: failed to install /a/b.apk: Failure [INSTALL_FAILED_X: it is too old]";
    assert_eq!(Guest::reason(errors), "INSTALL_FAILED_X: it is too old");
    let several = "adb: failed to finalize session\nFailure [INSTALL_FAILED_Y]";
    assert_eq!(Guest::reason(several), "INSTALL_FAILED_Y");
    assert_eq!(Guest::reason("one\nno space"), "no space");
}
