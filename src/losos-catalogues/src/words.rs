//! Text as the sources write it, made into plain text.

/// Text in HTML or Markdown, which F-Droid and Google Play mix freely.
pub struct Words<'a>(&'a str);

impl<'a> Words<'a> {
    pub fn of(text: &'a str) -> Self {
        Self(text)
    }

    /// Without tags, with a line's end where a block or `<br>` ended, and
    /// never more than one empty line.
    pub fn plain(&self) -> String {
        let mut out = String::with_capacity(self.0.len());
        let mut rest = self.0;
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            let Some(end) = rest[at..].find('>') else {
                rest = &rest[at..];
                break;
            };
            let tag = rest[at + 1..at + end].trim_start_matches('/');
            let name: String = tag
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            match name.to_ascii_lowercase().as_str() {
                "br" | "li" | "tr" => out.push('\n'),
                "p" | "div" | "ul" | "ol" | "h1" | "h2" | "h3" => out.push_str("\n\n"),
                // `a < b` is not a tag.
                "" => out.push_str(&rest[at..=at + end]),
                _ => {}
            }
            rest = &rest[at + end + 1..];
        }
        out.push_str(rest);
        Self::tidy(&Self::entities(&out))
    }

    fn entities(text: &str) -> String {
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&nbsp;", " ")
            .replace("&amp;", "&")
    }

    fn tidy(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut empty = 0;
        for line in text.lines().map(str::trim) {
            if line.is_empty() {
                empty += 1;
                continue;
            }
            if !out.is_empty() {
                out.push_str(if empty > 0 { "\n\n" } else { "\n" });
            }
            out.push_str(line);
            empty = 0;
        }
        out
    }

    /// The first line, for a summary, without the full stop the Store's
    /// other summaries do not have.
    pub fn line(&self) -> String {
        let plain = self.plain();
        let line = plain.lines().next().unwrap_or_default();
        line.strip_suffix('.').unwrap_or(line).to_owned()
    }

    /// Text for a part of an address or a form's field.
    pub fn encoded(&self) -> String {
        use std::fmt::Write;
        let mut out = String::with_capacity(self.0.len() * 2);
        for byte in self.0.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
                out.push(char::from(byte));
            } else {
                let _ = write!(out, "%{byte:02X}");
            }
        }
        out
    }
}
