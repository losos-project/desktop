//! The status with what the person has to answer first.

use app_support_common::question::Question;
use serde::Serialize;

use super::Status;
use crate::{choice::Choice, guest::Guest, observe::Observed};

/// The line of JSON that `status` prints.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Asked {
    #[serde(flatten)]
    status: Status,
    /// What to answer before the setup begins, or to choose the other system.
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<Question>,
}

impl Asked {
    pub fn of(guest: Guest) -> Self {
        let choice = Choice::on(guest);
        Self::with(Status::of(guest), choice, Observed::has_kvm())
    }

    fn with(status: Status, choice: Choice, has_kvm: bool) -> Self {
        let is_open = choice == Choice::Open || status.choice;
        let question = is_open.then(|| Choice::question(has_kvm));
        Self { status, question }
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
