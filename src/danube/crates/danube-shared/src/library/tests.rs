use super::*;

/// A library of its own for each test, which run at once.
fn library(test: &str) -> (Library, PathBuf) {
    let dir = std::env::temp_dir().join(format!("danube-library-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    (Library::open(Some(&dir)), dir)
}

#[test]
fn history_is_newest_first_once_each() {
    let (mut lib, dir) = library("history");
    assert!(lib.visit("https://a.example/", "A"));
    assert!(lib.visit("https://b.example/", "B"));
    assert!(lib.visit("https://a.example/", "A again"));
    assert!(!lib.visit("about:blank", ""));
    assert!(!lib.visit("danube-extension://x/popup.html", ""));
    let uris: Vec<_> = lib.history.iter().map(|p| p.uri.as_str()).collect();
    assert_eq!(uris, ["https://a.example/", "https://b.example/"]);
    assert_eq!(lib.history[0].title, "A again");
    // Read back as written.
    let again = Library::open(Some(&dir));
    assert_eq!(again.history, lib.history);
    lib.clear_history();
    assert!(Library::open(Some(&dir)).history.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bookmarks_toggle_and_take_late_titles() {
    let (mut lib, dir) = library("bookmarks");
    assert!(lib.toggle_bookmark("https://a.example/", ""));
    assert!(lib.is_bookmarked("https://a.example/"));
    assert_eq!(lib.bookmarks[0].label(), "https://a.example/");
    assert!(lib.retitle("https://a.example/", "A"));
    assert_eq!(Library::open(Some(&dir)).bookmarks[0].label(), "A");
    assert!(lib.toggle_bookmark("https://a.example/", "A"));
    assert!(!lib.is_bookmarked("https://a.example/"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_profile_keeps_nothing() {
    let mut lib = Library::open(None);
    assert!(!lib.visit("https://a.example/", "A"));
    assert!(!lib.toggle_bookmark("https://a.example/", "A"));
    assert!(lib.history.is_empty() && lib.bookmarks.is_empty());
}
