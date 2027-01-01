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

    /// The next `most` texts without a translation: the crates named `first`
    /// before the others, and the language that misses the most of them before
    /// the next.
    #[must_use]
    pub fn next(
        sources: &Sources,
        catalogue: &Catalogue,
        languages: &[Language],
        first: &[&str],
        most: usize,
    ) -> Self {
        let mut task = Self::default();
        let mut files = BTreeSet::new();
        for early in [true, false] {
            let among = |text: &&Text| first.contains(&text.area()) == early;
            let mut missing: Vec<(&Language, Vec<&Text>)> = languages
                .iter()
                .map(|language| {
                    let known = catalogue.known(sources, language);
                    let texts = sources.texts().iter().filter(among);
                    (
                        language,
                        texts
                            .filter(|text| !known.contains(text.english()))
                            .collect(),
                    )
                })
                .collect();
            missing.sort_by_key(|(_, texts)| std::cmp::Reverse(texts.len()));
            for (language, texts) in missing {
                for text in texts {
                    let file = (language, text.home());
                    let full = files.len() == Most::Files as usize && !files.contains(&file);
                    if task.0.len() == most || full {
                        return task;
                    }
                    files.insert(file);
                    task.0.push(Item {
                        language: language.clone(),
                        english: text.english().to_owned(),
                        place: text.place().to_owned(),
                    });
                }
            }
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
