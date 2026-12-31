//! A ping: `PING`, with a token this service signed without seeing it.

use crate::dates::Dates;

/// A token as it is spent: `<date>.<randomizer>.<signature>`, the last two in
/// base64url. The signature (RFC 9474) is over the randomizer and
/// [`Token::message`], and holds for that one day.
pub struct Token<'a> {
    day: &'a str,
    randomizer: &'a str,
    signature: &'a str,
}

impl<'a> Token<'a> {
    /// The parts of a token, or `None` for what is none.
    fn of(text: &'a str) -> Option<Self> {
        let mut parts = text.split('.');
        let (day, randomizer, signature) = (parts.next()?, parts.next()?, parts.next()?);
        let is_base64 = |part: &str, length: usize| {
            part.len() == length
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        };
        // 32 bytes, and the 256 of a signature by a key of 2048 bits.
        let valid =
            parts.next().is_none() && is_base64(randomizer, 43) && is_base64(signature, 342);
        valid.then_some(Self {
            day,
            randomizer,
            signature,
        })
    }

    /// What a token for `day` is a signature of.
    fn message(day: &str) -> String {
        format!("losos-ping {day}")
    }

    /// Input: the server's date as `YYYY-MM-DD`, a line end and the token.
    ///
    /// Output: `token`, the randomizer, the signature, the message and the
    /// counts to add the ping to, a line each. The host checks the signature.
    /// `bad <reason>` for anything else, such as another day's token.
    #[must_use]
    pub fn check(input: &str) -> String {
        let Some((today, text)) = input.split_once('\n') else {
            return "bad token".into();
        };
        let Some(dates) = Dates::of(today) else {
            return "bad date".into();
        };
        match Token::of(text) {
            None => "bad token".into(),
            Some(token) if token.day != today => "bad day".into(),
            Some(Token {
                randomizer,
                signature,
                ..
            }) => format!(
                "token\n{randomizer}\n{signature}\n{}\n{}",
                Self::message(today),
                dates.adds()
            ),
        }
    }
}

#[cfg(test)]
mod tests;
