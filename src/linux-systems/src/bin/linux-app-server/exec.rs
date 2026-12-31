//! How a desktop entry says to start its app.

/// The words of an `Exec=` line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exec(Vec<String>);

impl Exec {
    /// Splits it as the specification asks: at spaces, with double quotes
    /// around words that have some and a backslash before what would mean
    /// something in them. No file is opened, so `%f` and the like are
    /// nothing. An app with a broken line cannot be started.
    pub fn parse(line: &str) -> Option<Self> {
        let mut words = Vec::new();
        let mut word = None::<String>;
        let mut is_quoted = false;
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
                    if letters.next()? == '%' {
                        word.get_or_insert_default().push('%');
                    }
                }
                other => word.get_or_insert_default().push(other),
            }
        }
        words.extend(word);
        (!is_quoted && !words.is_empty()).then_some(Self(words))
    }

    pub fn words(&self) -> &[String] {
        &self.0
    }
}

#[cfg(test)]
mod tests;
