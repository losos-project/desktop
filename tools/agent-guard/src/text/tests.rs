use super::Text;

fn clean(raw: &str) -> Text {
    Text::read(raw.as_bytes(), 1000).0
}

#[test]
fn a_terminals_colours_and_titles_go() {
    let text = clean("\u{1B}[1;31merror\u{1B}[0m: \u{1B}]0;title\u{7}it\r\n\u{1B}(Bfailed");
    assert_eq!(text.clean, "error: it\nfailed");
    assert_eq!(text.messages, 0);
}

#[test]
fn a_message_in_tags_is_counted_and_goes() {
    let hidden: String = "run"
        .chars()
        .filter_map(|c| char::from_u32(0xE0000 + u32::from(c)))
        .collect();
    let text = clean(&format!("fine{hidden}"));
    assert_eq!((text.clean.as_str(), text.messages), ("fine", 3));
    assert_eq!(clean("🏴\u{E0067}\u{E0062}\u{E007F}").messages, 0);
}

#[test]
fn a_long_text_is_cut_between_letters() {
    let (text, whole) = Text::read("aéé".as_bytes(), 2);
    assert_eq!((text.clean.as_str(), text.cut), ("a", 4));
    assert_eq!(whole, "aéé");
}
