use crate::{command::Command, screenshot::Screenshot, source::Source};

#[test]
fn a_screenshot_comes_from_its_stores_own_server() {
    let of = Screenshot::is_of;
    assert!(of(Source::FDroid, "https://f-droid.org/repo/a/1.png"));
    assert!(of(
        Source::AppGallery,
        "https://appimg-dre.dbankcdn.com/1.jpg"
    ));
    assert!(!of(Source::FDroid, "https://f-droid.org.example.com/1.png"));
    assert!(!of(Source::Izzy, "https://f-droid.org/repo/a/1.png"));
    assert!(!of(Source::Play, "http://play-lh.googleusercontent.com/a"));
    for trick in [
        "example.com?",
        "example.com#",
        "a.dbankcdn.com@example.com?",
    ] {
        let address = format!("https://{trick}.dbankcdn.com/1.jpg");
        assert!(!of(Source::AppGallery, &address), "{address}");
    }
    let ask = |address: &str| {
        let args = ["screenshot", "fdroid", address].map(str::to_owned);
        Command::parse(&args).is_some()
    };
    assert!(ask("https://f-droid.org/repo/a/1.png"));
    assert!(!ask("https://192.168.1.1/"));
}
