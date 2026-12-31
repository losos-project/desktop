//! How a desktop entry says to start its app.

/// The words of an `Exec=` line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exec(Vec<String>);

impl Exec {
    /// Splits it as the specification asks: at spaces, with double quotes
    /// around words that have some and a backslash before what would mean
    /// something in them. The place of a file is kept as a null character,
    /// which no line has. An app with a broken line cannot be started.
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
                '%' => match letters.next()? {
                    '%' => word.get_or_insert_default().push('%'),
                    'f' | 'F' | 'u' | 'U' => word.get_or_insert_default().push('\0'),
                    _ => {}
                },
                '\0' => {}
                other => word.get_or_insert_default().push(other),
            }
        }
        words.extend(word);
        (!is_quoted && !words.is_empty()).then_some(Self(words))
    }

    /// The words that start it with `file`, or without one. An app that has
    /// no place for a file gets it last.
    pub fn words(&self, file: Option<&str>) -> Vec<String> {
        let has_place = self.0.iter().any(|word| word.contains('\0'));
        let with = |word: &String| match file {
            None if word == "\0" => None,
            file => Some(word.replace('\0', file.unwrap_or_default())),
        };
        let mut words: Vec<_> = self.0.iter().filter_map(with).collect();
        words.extend(file.filter(|_| !has_place).map(str::to_owned));
        words
    }
}

#[cfg(test)]
mod tests;
