//! Starting an app of this desktop with a file.

use std::path::Path;

/// The words of an `Exec=` line, with a file put in its place.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exec(Vec<String>);

impl Exec {
    /// Splits it as the specification asks: at spaces, with double quotes
    /// around words that have some and a backslash before what would mean
    /// something in them. An app that has no place for a file gets it last.
    pub fn with(line: &str, file: &Path) -> Option<Self> {
        let path = file.to_str()?;
        let (mut words, mut word) = (Vec::new(), None::<String>);
        let (mut is_quoted, mut has_file) = (false, false);
        let mut letters = line.chars();
        while let Some(letter) = letters.next() {
            match letter {
                '"' => {
                    is_quoted = !is_quoted;
                    word.get_or_insert_default();
                }
                '\\' if is_quoted => word.get_or_insert_default().push(letters.next()?),
                ' ' | '\t' if !is_quoted => words.extend(word.take()),
                '%' => {
                    let put = match letters.next()? {
                        '%' => "%".to_owned(),
                        'f' | 'F' => path.to_owned(),
                        'u' | 'U' => Self::address(path),
                        _ => continue,
                    };
                    has_file |= put != "%";
                    word.get_or_insert_default().push_str(&put);
                }
                other => word.get_or_insert_default().push(other),
            }
        }
        words.extend(word);
        if is_quoted || words.is_empty() {
            return None;
        }
        if !has_file {
            words.push(path.to_owned());
        }
        Some(Self(words))
    }

    pub fn words(&self) -> &[String] {
        &self.0
    }

    /// The path as a URL.
    pub fn address(path: &str) -> String {
        let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"-._~/".contains(byte);
        let letters = path.as_bytes().iter().map(|byte| {
            if plain(byte) {
                char::from(*byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        });
        std::iter::once("file://".to_owned())
            .chain(letters)
            .collect()
    }

    /// The path of a URL that names a file here, or what is a path already.
    pub fn path(address: &str) -> Option<String> {
        let Some(rest) = address.strip_prefix("file://") else {
            return Some(address.to_owned());
        };
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let mut bytes = Vec::new();
        let mut left = rest.as_bytes();
        while let Some((byte, more)) = left.split_first() {
            left = more;
            if *byte == b'%' {
                let (two, more) = more.split_at_checked(2)?;
                bytes.push(u8::from_str_radix(str::from_utf8(two).ok()?, 16).ok()?);
                left = more;
            } else {
                bytes.push(*byte);
            }
        }
        String::from_utf8(bytes).ok()
    }
}

#[cfg(test)]
mod tests;
