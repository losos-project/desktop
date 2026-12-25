//! What encrypted DNS is set to, as a word in a settings file.

/// What encrypted DNS is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// On, with the network's server asked while a captive portal is in
    /// the way.
    On,
    /// On, with no exception at all.
    Strict,
}

impl Mode {
    pub(super) fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::On => "on",
            Mode::Strict => "strict",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        [Mode::Off, Mode::On, Mode::Strict]
            .into_iter()
            .find(|mode| mode.word() == word)
    }
}

/// The words of a settings file, without blank lines and `#` comments.
pub(super) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
}

/// The mode on the first line of `text`, if there is one.
pub(super) fn choice(text: &str) -> Option<Mode> {
    Mode::from_word(lines(text).next()?)
}
