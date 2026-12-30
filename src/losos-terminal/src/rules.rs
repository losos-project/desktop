//! What a command may be asked from inside the container.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A command of the computer's.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Program {
    /// The program itself. The container only names the command.
    path: PathBuf,
    /// Options that change nothing about what a command may do. Only these
    /// may be among the words of a rule. One that ends in `=` has a value.
    options: Vec<String>,
    /// The commands that run at once.
    free: Vec<Rule>,
    /// The commands that run once the person says yes.
    asks: Vec<Rule>,
}

/// Words a command is made of. `*` is any one word, `https://*` one that
/// begins so, and `...` any more of them. `anything` alone is every command,
/// with any option.
#[derive(Clone, Debug, Deserialize)]
#[serde(from = "String")]
pub struct Rule(Vec<String>);

impl From<String> for Rule {
    fn from(text: String) -> Self {
        Self(text.split_whitespace().map(str::to_owned).collect())
    }
}

/// What happens to a command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Runs,
    Asks,
    Refused,
}

impl Program {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn verdict(&self, words: &[String]) -> Verdict {
        let harmless = |word: &&String| !self.options.iter().any(|o| Self::is(o, word));
        let left: Vec<_> = words.iter().filter(harmless).map(String::as_str).collect();
        let any = |rules: &[Rule]| rules.iter().any(|rule| rule.fits(&left));
        if any(&self.free) {
            Verdict::Runs
        } else if any(&self.asks) {
            Verdict::Asks
        } else {
            Verdict::Refused
        }
    }

    fn is(option: &str, word: &str) -> bool {
        word == option || (option.ends_with('=') && word.starts_with(option))
    }
}

impl Rule {
    fn fits(&self, words: &[&str]) -> bool {
        if self.0 == ["anything"] {
            return true;
        }
        let plain = |word: &&str| !word.starts_with('-');
        let mut words = words.iter();
        for expected in &self.0 {
            let fits = match expected.as_str() {
                "..." => return words.all(plain),
                "*" => words.next().is_some_and(plain),
                literal => words.next().is_some_and(|word| {
                    let begins = literal.strip_suffix('*');
                    *word == literal || begins.is_some_and(|begins| word.starts_with(begins))
                }),
            };
            if !fits {
                return false;
            }
        }
        words.next().is_none()
    }
}

#[cfg(test)]
mod tests;
