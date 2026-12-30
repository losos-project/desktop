//! Text from outside, as an agent may have it.

use crate::letters::Hidden;

/// Cleaned text: without what a person would not see, and not too long.
#[derive(Debug)]
pub struct Text {
    clean: String,
    messages: usize,
    cut: usize,
}

impl Text {
    pub fn clean(&self) -> &str {
        &self.clean
    }

    /// Characters taken out that can only be a hidden message.
    pub fn messages(&self) -> usize {
        self.messages
    }

    /// How many bytes at the end were left out.
    pub fn cut(&self) -> usize {
        self.cut
    }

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
mod tests;
