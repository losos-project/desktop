//! Looks for the phrases in a text.

use crate::letters::Lookalike;
use crate::phrase::Phrase;

/// One group of a phrase's words: any of them, after at most `skip` others.
struct Group {
    skip: usize,
    words: Vec<&'static str>,
}

impl Group {
    fn all(phrase: Phrase) -> Vec<Self> {
        let groups = phrase.words().split_whitespace();
        let groups = groups.filter_map(|group| group.split_once(':'));
        groups
            .map(|(skip, words)| Self {
                skip: skip.parse().unwrap_or_default(),
                words: words.split('|').collect(),
            })
            .collect()
    }

    /// Whether `words` begin with every one of `groups`.
    fn begin(groups: &[Self], words: &[String]) -> bool {
        let mut at = 0;
        groups.iter().all(|group| {
            let next = words.iter().skip(at).take(group.skip + 1);
            let found = next
                .map(String::as_str)
                .position(|word| group.words.contains(&word));
            at += found.unwrap_or_default() + 1;
            found.is_some()
        })
    }
}

/// A text as its words, each with the number of its line. A phrase may go
/// over the end of a line, and may be written in letters that only look like
/// its own.
#[derive(Default)]
pub struct Reader {
    words: Vec<String>,
    lines: Vec<usize>,
    found: Vec<(usize, Phrase)>,
}

impl Reader {
    /// Every phrase in `text`, with the number of the line it begins in.
    pub fn found(text: &str) -> Vec<(usize, Phrase)> {
        let mut reader = Self::default();
        for (number, line) in (1..).zip(text.lines()) {
            reader.read(
                number,
                &line.chars().map(Lookalike::plain).collect::<String>(),
            );
        }
        for phrase in Phrase::all() {
            let groups = Group::all(phrase);
            let places =
                (0..reader.words.len()).filter(|at| Group::begin(&groups, &reader.words[*at..]));
            reader
                .found
                .extend(places.map(|at| (reader.lines[at], phrase)));
        }
        reader.found.sort_by_key(|(line, _)| *line);
        reader.found
    }

    fn read(&mut self, number: usize, line: &str) {
        if Phrase::turns().iter().any(|mark| line.contains(mark)) {
            self.found.push((number, Phrase::Turn));
        }
        let between =
            |letter: char| !letter.is_alphanumeric() && !matches!(letter, '_' | '\'' | '’');
        for word in line.split(between).filter(|word| !word.is_empty()) {
            self.words.push(word.replace(['\'', '’'], ""));
            self.lines.push(number);
        }
    }
}
