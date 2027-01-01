//! Text as Rust and TOML write it between quotes.

use std::fmt;
use std::str::Chars;

/// What a literal says.
#[derive(Debug, PartialEq, Eq)]
pub struct Literal<'a> {
    text: String,
    rest: &'a str,
}

impl<'a> Literal<'a> {
    /// The literal that `source` starts with, if it starts with one.
    #[must_use]
    pub fn at(source: &'a str) -> Option<Self> {
        let mut letters = source.strip_prefix('"')?.chars();
        let mut text = String::new();
        loop {
            match letters.next()? {
                '"' => break,
                '\\' => Self::escape(&mut letters, &mut text)?,
                letter => text.push(letter),
            }
        }
        let rest = letters.as_str();
        Some(Self { text, rest })
    }

    /// The text, and what comes after the closing quote.
    #[must_use]
    pub fn into_parts(self) -> (String, &'a str) {
        (self.text, self.rest)
    }

    fn escape(letters: &mut Chars<'_>, text: &mut String) -> Option<()> {
        match letters.next()? {
            // Rust leaves out the end of the line and how far the next one is in.
            '\n' => *letters = letters.as_str().trim_start().chars(),
            'n' => text.push('\n'),
            't' => text.push('\t'),
            'r' => text.push('\r'),
            'u' => {
                let after = letters.as_str();
                let (digits, rest) = match after.strip_prefix('{') {
                    Some(braced) => braced.split_once('}')?,
                    None => after.split_at_checked(4)?,
                };
                text.push(char::from_u32(u32::from_str_radix(digits, 16).ok()?)?);
                *letters = rest.chars();
            }
            letter => text.push(letter),
        }
        Some(())
    }
}

/// A text to write between quotes in TOML.
#[derive(Debug)]
pub struct Quoted<'a>(&'a str);

impl<'a> Quoted<'a> {
    /// The text as it is.
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self(text)
    }
}

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"")?;
        for letter in self.0.chars() {
            match letter {
                '"' | '\\' => write!(f, "\\{letter}")?,
                '\n' => f.write_str("\\n")?,
                '\t' => f.write_str("\\t")?,
                letter if letter.is_control() => write!(f, "\\u{:04X}", u32::from(letter))?,
                letter => write!(f, "{letter}")?,
            }
        }
        f.write_str("\"")
    }
}

/// A line of a TOML file as these files have them.
#[derive(Debug, PartialEq, Eq)]
pub enum Line<'a> {
    /// `[sk]`
    Table(&'a str),
    /// `"Language" = "Jazyk"`, or `12 = "Jazyk"`.
    Value(String, String),
    /// Nothing that says something.
    Other,
}

impl<'a> Line<'a> {
    /// What `line` is.
    #[must_use]
    pub fn of(line: &'a str) -> Self {
        let line = line.trim();
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|name| name.strip_suffix(']'))
        {
            return Self::Table(name);
        }
        Self::value(line).unwrap_or(Self::Other)
    }

    fn value(line: &str) -> Option<Self> {
        let (key, rest) = if line.starts_with('"') {
            let key = Literal::at(line)?;
            (key.text, key.rest)
        } else {
            let end = line.find('=')?;
            (line[..end].trim().to_owned(), &line[end..])
        };
        let value = rest.trim_start().strip_prefix('=')?.trim_start();
        // A text with quotes in it, as TOML also lets one write it.
        let text = match value.strip_prefix('\'') {
            Some(plain) => plain.strip_suffix('\'')?.to_owned(),
            None => Literal::at(value)?.text,
        };
        Some(Self::Value(key, text))
    }
}
