//! Apple's licence, which allows its systems on its own devices only: the
//! person is told once, and decides.

use std::fs;

use app_support_common::question::{Card, Question};
use losos_words::t;

use crate::{places::Places, system::System};

/// The question, which the system's page asks, or else a card.
pub struct Licence;

impl Licence {
    /// Whether the person agrees, now or before. Otherwise waits for them.
    pub fn agree(system: System, places: &Places) -> Result<bool, String> {
        let Some(question) = Self::question(system, places) else {
            return Ok(true);
        };
        match Card::at(places.card()).ask(system.name(), &question)? {
            Some(_) => Self::settle(places).map(|()| true),
            // The page may have taken the card away with a yes.
            None => Ok(Self::is_settled(places)),
        }
    }

    /// Takes the answer `id` that the person gave on the page. A setup that
    /// waits for it then goes on, or ends with a no.
    pub fn answer(system: System, places: &Places, id: &str) -> Result<bool, String> {
        let question = Self::question(system, places);
        let agrees = question.is_none_or(|question| question.answer(id).is_some());
        if agrees {
            places.make().map_err(|error| error.to_string())?;
            Self::settle(places)?;
        }
        Card::at(places.card()).close();
        Ok(agrees)
    }

    /// What there is to ask before `system` is set up, if anything.
    pub fn question(system: System, places: &Places) -> Option<Question> {
        if places.is_set_up() || Self::is_settled(places) {
            return None;
        }
        let name = system.name();
        let why = t!(
            "Apple's licence allows %{name} only on Apple's own devices, so running it here \
             breaks that licence.",
            name
        );
        let question = Question::new(t!("This PC is not made by Apple"), why);
        Some(question.or("yes", t!("Set up %{name} anyway", name)))
    }

    fn settle(places: &Places) -> Result<(), String> {
        fs::write(places.accepted(), "").map_err(|error| error.to_string())
    }

    /// Whether there is nothing to ask, or no longer.
    fn is_settled(places: &Places) -> bool {
        places.accepted().exists()
            || fs::read_to_string("/sys/class/dmi/id/sys_vendor")
                .is_ok_and(|vendor| vendor.trim() == "Apple Inc.")
    }
}

#[cfg(test)]
mod tests;
