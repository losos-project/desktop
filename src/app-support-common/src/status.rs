//! What a system is doing, as every app support says it.

use serde::Serialize;

use crate::question::Question;

/// Where a system is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    New,
    SettingUp,
    Failed,
    Off,
    Starting,
    Running,
}

/// The status, printed as a line of JSON.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    state: State,
    detail: String,
    /// How far the step under way is, from 0 to 100, when that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<f64>,
    /// The setup's step under way, in `steps`.
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    steps: Vec<String>,
    /// What the person has to answer before a setup begins.
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<Question>,
}

impl Status {
    #[must_use]
    pub fn new(state: State, detail: impl Into<String>) -> Self {
        Self {
            state,
            detail: detail.into(),
            percent: None,
            step: None,
            steps: Vec::new(),
            question: None,
        }
    }

    /// The same with what the person has to answer first, if anything.
    #[must_use]
    pub fn asking(self, question: Option<Question>) -> Self {
        Self { question, ..self }
    }

    /// The same at `step` of a setup's `steps`, and how far that one is.
    #[must_use]
    pub fn at(self, step: usize, steps: Vec<String>, percent: Option<f64>) -> Self {
        Self {
            percent,
            step: Some(step),
            steps,
            ..self
        }
    }

    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }

    #[must_use]
    pub const fn percent(&self) -> Option<f64> {
        self.percent
    }

    #[must_use]
    pub const fn step(&self) -> Option<usize> {
        self.step
    }

    #[must_use]
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}
