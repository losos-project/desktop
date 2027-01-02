//! A question a setup waits for: the app's page asks it, or else a card.

use losos_words::t;
use serde::Serialize;

pub use card::Card;

/// What the person is asked, as the status tells it to the app's page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Question {
    title: String,
    text: String,
    answers: Vec<Answer>,
}

/// An answer that goes on with the setup. Cancel, which does not, is always
/// there as well.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    id: &'static str,
    label: String,
}

impl Question {
    #[must_use]
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            answers: Vec::new(),
        }
    }

    /// With the answer `id`, whose button says `label`.
    #[must_use]
    pub fn or(mut self, id: &'static str, label: impl Into<String>) -> Self {
        let label = label.into();
        self.answers.push(Answer { id, label });
        self
    }

    /// The ID of the answer called `name`.
    #[must_use]
    pub fn answer(&self, name: &str) -> Option<&'static str> {
        let ids = self.answers.iter().map(|answer| answer.id);
        ids.into_iter().find(|id| *id == name)
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The card's words for `notify-send`, which prints the card's number
    /// and then the answer.
    fn words(&self, app: &str) -> Vec<String> {
        let options = ["--icon=computer", "--expire-time=0", "--print-id"].map(str::to_owned);
        let answers = self.answers.iter();
        let answers = answers.map(|answer| format!("--action={}={}", answer.id, answer.label));
        [format!("--app-name={app}")]
            .into_iter()
            .chain(options)
            .chain(answers)
            .chain([format!("--action=no={}", t!("Cancel"))])
            .chain([self.title.clone(), self.text.clone()])
            .collect()
    }
}

mod card;

#[cfg(test)]
mod tests;
