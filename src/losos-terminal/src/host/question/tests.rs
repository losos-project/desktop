use super::*;

fn asked(words: &[&str]) -> Request {
    let words = words.iter().map(|&word| word.to_owned()).collect();
    Request::new("flatpak", words, "/".into(), std::iter::empty())
}

#[test]
fn what_would_not_show_is_shown() {
    let request = asked(&["install", "a b", "", "c\nd", "e\u{202e}f"]);
    let line = Asked(&request).to_string();
    assert_eq!(line, r#"flatpak install "a b" "" "c\nd" "e\u{202e}f""#);
}

#[test]
fn a_command_nobody_can_read_whole_is_not_asked() {
    let long = "x".repeat(700);
    assert!(Asked(&asked(&[&long])).question().is_err());
    assert!(Asked(&asked(&["update"])).question().is_ok());
}
