//! What a translator gave back, checked before it goes into `locales/`.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Catalogue, Item, Line, Sources, Task};

/// Why a translation is left out. The text then counts as untranslated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// There is none.
    Missing,
    /// It has other `%{name}`s than the English text.
    Names,
    /// It has an address that the English text does not have.
    Address,
    /// It is far too long, or has lines or letters that no screen shows.
    Form,
}

impl Fault {
    /// What the report says.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "not translated",
            Self::Names => "does not have the same %{names}",
            Self::Address => "has an address of its own",
            Self::Form => "has the wrong length or hidden characters",
        }
    }
}

/// The translations of a task.
#[derive(Debug)]
pub struct Answer {
    items: Vec<(Item, Result<String, Fault>)>,
}

impl Answer {
    /// What `toml` says to `task`, by the numbers the texts have there.
    #[must_use]
    pub fn to(task: Task, toml: &str) -> Self {
        let mut texts: BTreeMap<usize, String> = toml
            .lines()
            .filter_map(|line| match Line::of(line) {
                Line::Value(number, text) => Some((number.parse().ok()?, text)),
                Line::Table(_) | Line::Other => None,
            })
            .collect();
        let items = task
            .into_items()
            .into_iter()
            .zip(1..)
            .map(|(item, number)| {
                let text = texts.remove(&number).unwrap_or_default();
                let text = text.trim();
                let checked = match Self::fault(item.english(), text) {
                    None => Ok(text.to_owned()),
                    Some(fault) => Err(fault),
                };
                (item, checked)
            });
        Self {
            items: items.collect(),
        }
    }

    /// What is wrong with `text` as a translation of `english`.
    #[must_use]
    pub fn fault(english: &str, text: &str) -> Option<Fault> {
        let hidden = |letter: char| {
            (letter.is_control() && letter != '\n')
                || matches!(letter, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFFD}')
        };
        let length = |text: &str| text.chars().count();
        if text.is_empty() {
            Some(Fault::Missing)
        } else if Self::names(english) != Self::names(text) {
            Some(Fault::Names)
        } else if text.contains("://") && !english.contains("://") {
            Some(Fault::Address)
        } else if text.chars().any(hidden)
            || text.contains('\n') && !english.contains('\n')
            || length(text) > 3 * length(english) + 40
        {
            Some(Fault::Form)
        } else {
            None
        }
    }

    fn names(text: &str) -> BTreeSet<&str> {
        let after = text.split("%{").skip(1);
        after
            .filter_map(|rest| Some(rest.split_once('}')?.0))
            .collect()
    }

    /// Puts the translations into `catalogue`, and takes out of the same files
    /// what the code does not say any more. Returns how it went, in Markdown.
    ///
    /// # Errors
    /// When a file cannot be written.
    pub fn land(&self, sources: &Sources, catalogue: &Catalogue) -> Result<String, String> {
        let mut files = BTreeMap::new();
        let mut counts = BTreeMap::new();
        let mut left_out = Vec::new();
        for (item, checked) in &self.items {
            let (good, all) = counts.entry(item.language()).or_insert((0, 0));
            *all += 1;
            match checked {
                Ok(text) => {
                    let Some(source) = sources.find(item.english()) else {
                        continue;
                    };
                    *good += 1;
                    files
                        .entry((source.home(), item.language()))
                        .or_insert_with(|| (source, catalogue.entries(source, item.language())))
                        .1
                        .add(item.english(), text);
                }
                Err(fault) => {
                    let (tag, english) = (item.language().tag(), item.english());
                    left_out.push(format!("- {tag}, {english:?}: {}\n", fault.name()));
                }
            }
        }
        for ((home, language), (source, mut entries)) in files {
            entries.keep(|english| {
                let text = sources.find(english);
                text.is_some_and(|text| text.home() == home)
            });
            catalogue.save(source, language, &entries)?;
        }
        let mut said: Vec<String> = counts
            .into_iter()
            .map(|(language, (good, all))| format!("- {}: {good} of {all} texts\n", language.tag()))
            .collect();
        if !left_out.is_empty() {
            said.push("\nLeft out, to be tried again:\n\n".into());
            said.append(&mut left_out);
        }
        Ok(said.concat())
    }
}
