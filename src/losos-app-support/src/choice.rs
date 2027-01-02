//! Which system macOS app support runs here: a Mac runs macOS, and on any
//! other computer the person decides, once.

use std::fs;

use app_support_common::{
    question::{Card, Question},
    sleep::Sleep,
};
use losos_words::t;

use crate::{guest::Guest, observe::Observed, places::Places};

/// The person's answer to the question a PC that is not a Mac gets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choice {
    /// No question: this is a Mac, or the guest is Windows.
    Unasked,
    /// Not answered.
    Open,
    /// macOS, where Apple's licence does not allow it.
    MacOs,
    PureDarwin,
}

impl Choice {
    pub fn on(guest: Guest) -> Self {
        if guest == Guest::Windows || Self::is_a_mac() {
            Self::Unasked
        } else {
            Self::noted(&Places::of(guest))
        }
    }

    /// The answer kept in `places`.
    fn noted(places: &Places) -> Self {
        let answers = [Self::MacOs, Self::PureDarwin];
        let noted = |answer: &Self| answer.note().is_some_and(|note| places.noted(note));
        answers.into_iter().find(noted).unwrap_or(Self::Open)
    }

    /// Whether the person answered, and so can change their mind.
    pub fn is_answer(self) -> bool {
        matches!(self, Self::MacOs | Self::PureDarwin)
    }

    /// The sleep of `guest`, or of what runs in its place.
    pub fn sleep(self, guest: Guest) -> Sleep {
        Sleep::of(match self {
            Self::PureDarwin => "puredarwin",
            _ => guest.prefix(),
        })
    }

    /// The question. macOS runs under KVM only; `PureDarwin` can be emulated,
    /// slowly.
    pub fn question(has_kvm: bool) -> Question {
        let title = t!("This PC is not a Mac");
        let puredarwin = t!("Use PureDarwin");
        if has_kvm {
            let why = t!(
                "Apple's licence allows macOS only on Apple hardware, so running it here breaks \
                 that licence. PureDarwin is free to run anywhere and opens some Mac apps."
            );
            let question = Question::new(title, why).or("puredarwin", puredarwin);
            question.or("macos", t!("Set up %{name} anyway", name = "macOS"))
        } else {
            let why = t!(
                "macOS can't run here: Apple's licence allows it only on Apple hardware, and \
                 hardware virtualisation (KVM) is off. PureDarwin opens some Mac apps, but will \
                 be slow."
            );
            Question::new(title, why).or("puredarwin", puredarwin)
        }
    }

    /// The system to run, `macos` or `puredarwin`. Without an answer a card
    /// asks for it and this waits; none when the person wants neither.
    pub fn ask(guest: Guest) -> Result<Option<&'static str>, String> {
        let places = Places::of(guest);
        if Self::on(guest) == Self::Open {
            let question = Self::question(Observed::has_kvm());
            let answer = Card::at(places.card()?).ask(guest.name(), &question)?;
            if let Some(chosen) = answer.and_then(Self::called) {
                chosen.keep(&places)?;
            }
        }
        // The page may have taken the card away with an answer.
        Ok(Self::on(guest).key())
    }

    /// Takes the answer `id` that the person gave on the page, and says
    /// whether there is something to set up. What waits for the card goes on.
    pub fn answer(guest: Guest, id: &str) -> Result<bool, String> {
        let places = Places::of(guest);
        let question = Self::question(Observed::has_kvm());
        let chosen = question.answer(id).and_then(Self::called);
        if let Some(chosen) = chosen {
            chosen.keep(&places)?;
        }
        Card::at(places.card()?).close();
        Ok(chosen.is_some())
    }

    /// Keeps it as the person's answer, in the place of any other.
    fn keep(self, places: &Places) -> Result<(), String> {
        places
            .forget(Self::noted(places).note())
            .and_then(|()| places.note(self.note()))
            .map_err(|error| error.to_string())
    }

    /// Drops the answer, so that the next setup asks again.
    pub fn forget(guest: Guest) -> Result<(), String> {
        let places = Places::of(guest);
        let note = Self::noted(&places).note();
        places.forget(note).map_err(|error| error.to_string())
    }

    fn called(id: &str) -> Option<Self> {
        let answers = [Self::MacOs, Self::PureDarwin];
        answers.into_iter().find(|answer| answer.key() == Some(id))
    }

    /// What the launcher and the question's answers call the system.
    const fn key(self) -> Option<&'static str> {
        match self {
            Self::Unasked | Self::MacOs => Some("macos"),
            Self::PureDarwin => Some("puredarwin"),
            Self::Open => None,
        }
    }

    /// The file that keeps the answer.
    const fn note(self) -> Option<&'static str> {
        match self {
            Self::MacOs => Some("not-a-mac-accepted"),
            Self::PureDarwin => Some("puredarwin-chosen"),
            Self::Unasked | Self::Open => None,
        }
    }

    fn is_a_mac() -> bool {
        fs::read_to_string("/sys/class/dmi/id/sys_vendor")
            .is_ok_and(|vendor| vendor.trim() == "Apple Inc.")
    }
}

#[cfg(test)]
mod tests;
