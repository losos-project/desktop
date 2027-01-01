//! What the person is asked before a command runs.

use std::fmt;

use losos_asking::Question;
use losos_words::t;
use miette::{Result, bail};

use crate::request::Request;

/// A command as the person reads it: each word as it is, or in quotes with
/// everything that would not show.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a>(&'a Request);

impl<'a> Asked<'a> {
    pub const fn new(request: &'a Request) -> Self {
        Self(request)
    }

    /// What a dialog has room for. A longer command would not be read whole.
    const fn longest() -> usize {
        600
    }

    pub fn question(self) -> Result<Question> {
        let command = self.to_string();
        if command.chars().count() > Self::longest() {
            bail!(
                "{}",
                t!("the command is too long to show you before it runs")
            );
        }
        let question = Question::new(t!("Run this on your computer?"), command)
            .from_app("", t!("A program in the terminal asks"))
            .with_buttons(t!("Run"), t!("Don't Run"))
            .with_icon("utilities-terminal");
        Ok(question)
    }
}

impl fmt::Display for Asked<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.name())?;
        for word in self.0.words() {
            let plain = |c: char| c.is_ascii_alphanumeric() || "-_=+./:,@%~".contains(c);
            if !word.is_empty() && word.chars().all(plain) {
                write!(f, " {word}")?;
            } else {
                write!(f, " {word:?}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
