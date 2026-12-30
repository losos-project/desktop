//! What a check says.

use std::fmt::{Display, Formatter, Result};
use std::process::ExitCode;

/// Either way its text goes to standard output, and the exit code says which
/// of the two it is.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// What the next step takes.
    Passed(String),
    /// Why there is no next step, in Markdown.
    Refused(Vec<String>),
}

impl Outcome {
    /// 3 is a refusal, apart from the 1 of a check that could not be made.
    #[must_use = "it says whether there is a next step"]
    pub fn code(&self) -> ExitCode {
        match self {
            Self::Passed(_) => ExitCode::SUCCESS,
            Self::Refused(_) => ExitCode::from(3),
        }
    }
}

impl Display for Outcome {
    fn fmt(&self, to: &mut Formatter<'_>) -> Result {
        match self {
            Self::Passed(text) => to.write_str(text),
            Self::Refused(reasons) => reasons
                .iter()
                .try_for_each(|reason| writeln!(to, "- {reason}")),
        }
    }
}
