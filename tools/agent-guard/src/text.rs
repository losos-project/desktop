//! Text from outside, as an agent may have it.

use crate::letters::Hidden;

/// Cleaned text: without what a person would not see, and not too long.
#[derive(Debug)]
pub struct Text {
    pub clean: String,
    /// Characters taken out that can only be a hidden message.
    pub messages: usize,
    /// How many bytes at the end were left out.
    pub cut: usize,
}

impl Text {
    /// Reads `raw`, of which the agent gets `limit` bytes at most. All of it
    /// is cleaned, so that what is cut off is checked too.
    pub fn read(raw: &[u8], limit: usize) -> (Self, String) {
        let raw = String::from_utf8_lossy(raw);
        let mut whole = String::with_capacity(raw.len());
        let mut messages = 0;
        let mut flag = false;
        let mut letters = raw.chars().peekable();
        while let Some(letter) = letters.next() {
            match Hidden::of(letter) {
                None => {
                    whole.push(letter);
                    // The flags of England, Scotland and Wales have tags.
                    flag = letter == '\u{1F3F4}';
                }
                Some(Hidden::Control) if letter == '\u{1B}' => Self::skip_sequence(&mut letters),
                Some(hidden) => messages += usize::from(hidden.is_a_message() && !flag),
            }
        }
        let mut end = limit.min(whole.len());
        while !whole.is_char_boundary(end) {
            end -= 1;
        }
        let text = Self {
            clean: whole[..end].to_owned(),
            messages,
            cut: whole.len() - end,
        };
        (text, whole)
    }

    /// The rest of a terminal's escape sequence: `[31m`, or a title or link
    /// up to its end.
    fn skip_sequence(letters: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        match letters.next_if(|next| matches!(next, '[' | ']' | '(' | ')')) {
            Some('[') => {
                while letters.next_if(|next| matches!(next, ' '..='?')).is_some() {}
                letters.next_if(|next| matches!(next, '@'..='~'));
            }
            Some(']') => {
                while let Some(next) = letters.next_if(|next| *next != '\n') {
                    if next == '\u{7}' || next == '\u{1B}' {
                        letters.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            Some(_) => {
                letters.next_if(char::is_ascii_alphanumeric);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
