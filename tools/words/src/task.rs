//! What a translator gets to do.

use std::collections::BTreeSet;
use std::fmt;

use crate::literal::Quoted;
use crate::{Catalogue, Language, Line, Sources, Text};

/// A text to translate into a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    language: Language,
    english: String,
    place: String,
}

impl Item {
    /// The language it goes into.
    #[must_use]
    pub const fn language(&self) -> &Language {
        &self.language
    }

    /// The text, in English.
    #[must_use]
    pub fn english(&self) -> &str {
        &self.english
    }
}

/// Texts to translate, each with a number from 1 on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Task(Vec<Item>);

/// More files than this in one change are refused (tools/agent-guard).
enum Most {
    Files = 20,
}

impl Task {
    /// The texts in their order.
    #[must_use]
    pub fn into_items(self) -> Vec<Item> {
        self.0
    }

    /// The next `most` texts without a translation, all in one language: a small
    /// model that gets two mixes them up. It is the one that misses the most
    /// texts of the crates named `first`, which also come before its others.
    #[must_use]
    pub fn next(
        sources: &Sources,
        catalogue: &Catalogue,
        languages: &[Language],
        first: &[&str],
        most: usize,
    ) -> Self {
        let missing = languages.iter().map(|language| {
            let known = catalogue.known(sources, language);
            let texts = sources.texts().iter();
            let (early, late): (Vec<&Text>, Vec<&Text>) = texts
                .filter(|text| !known.contains(text.english()))
                .partition(|text| text.is_in(first));
            (language, early, late)
        });
        // Of several that miss as many, the last is the greatest.
        let chosen = missing
            .rev()
            .max_by_key(|(_, early, late)| (early.len(), late.len()));
        let mut task = Self::default();
        let Some((language, early, late)) = chosen else {
            return task;
        };
        let mut files = BTreeSet::new();
        for text in early.into_iter().chain(late).take(most) {
            files.insert(text.home());
            if files.len() > Most::Files as usize {
                break;
            }
            task.0.push(Item {
                language: language.clone(),
                english: text.english().to_owned(),
                place: text.place().to_owned(),
            });
        }
        task
    }

    /// The task that [`Task::fmt`] wrote.
    #[must_use]
    pub fn of(toml: &str) -> Self {
        let mut language = None;
        let mut place = "";
        let mut items = Vec::new();
        for line in toml.lines() {
            if let Some(comment) = line.strip_prefix("# ") {
                place = comment;
            }
            match (Line::of(line), &language) {
                (Line::Table(tag), _) => language = Some(Language::tagged(tag)),
                (Line::Value(_, english), Some(language)) => items.push(Item {
                    language: language.clone(),
                    english,
                    place: place.to_owned(),
                }),
                _ => {}
            }
        }
        Self(items)
    }
}

impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut last = None;
        for (at, item) in self.0.iter().enumerate() {
            if last != Some(&item.language) {
                writeln!(f, "[{}]", item.language.tag())?;
                last = Some(&item.language);
            }
            writeln!(
                f,
                "# {}\n{} = {}",
                item.place,
                at + 1,
                Quoted::new(&item.english)
            )?;
        }
        Ok(())
    }
}
