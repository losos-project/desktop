// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! `batchexecute`, the one address play.google.com's pages send all their
//! questions to, several at a time.

use std::collections::HashMap;

use serde_json::Value;

use crate::{error::Error, http::Client, locale::Locale, words::Words};

/// A question, and the word its answer comes back under.
pub struct Question {
    /// Which of Google's procedures it is for.
    procedure: &'static str,
    /// What it asks, as JSON.
    argument: String,
    key: String,
}

impl Question {
    /// The first page of a search. Which parts of an answer to send is
    /// copied from Google Play's own pages, and means nothing without those.
    pub fn search(words: &str) -> Self {
        let quoted = Value::from(words);
        Self {
            procedure: "lGYRle",
            argument: format!(
                "[[[],{},[{quoted}],4,[null,1],null,null,[]]]",
                include_str!("tokens/search.json").trim_end()
            ),
            key: words.to_owned(),
        }
    }

    /// An app's own page, with the parts to send copied as well.
    pub fn app(id: &str) -> Self {
        let quoted = Value::from(id);
        Self {
            procedure: "Ws7gDc",
            argument: format!(
                "[{},[[{quoted},7]]]",
                include_str!("tokens/metadata.json").trim_end()
            ),
            key: id.to_owned(),
        }
    }

    fn json(&self) -> String {
        let argument = Value::from(self.argument.as_str());
        let tag = Value::from(format!("losos@{}", self.key));
        format!("[\"{}\",{argument},null,{tag}]", self.procedure)
    }
}

pub struct Rpc<'a> {
    client: &'a Client,
    locale: &'a Locale,
}

impl<'a> Rpc<'a> {
    pub fn new(client: &'a Client, locale: &'a Locale) -> Self {
        Self { client, locale }
    }

    pub fn ask(&self, questions: &[Question]) -> Result<HashMap<String, Value>, Error> {
        let questions: Vec<String> = questions
            .iter()
            .map(|question| Words::of(&question.json()).encoded())
            .collect();
        // Aurora found Google Play to accept exactly this white space.
        let body = format!("f.req=[[\n{:16}{}\n{:12}]]", "", questions.join(","), "");
        let url = format!(
            "https://play.google.com/_/PlayStoreUi/data/batchexecute?hl={}&gl={}",
            self.locale.language(),
            self.locale.country()
        );
        let form = "application/x-www-form-urlencoded;charset=utf-8".to_owned();
        let answer = self
            .client
            .post(&url, &[("Content-Type", form)], body.as_bytes(), 32)?;
        Self::answers(&String::from_utf8_lossy(&answer))
    }

    /// Every answer is a list on a line of its own, with the JSON that was
    /// asked for in a string.
    pub fn answers(text: &str) -> Result<HashMap<String, Value>, Error> {
        let wrong = |e: serde_json::Error| Error::Unexpected("Google Play", e.to_string());
        let mut answers = HashMap::new();
        let lines = text.lines().filter(|line| line.starts_with("[[\"wrb.fr"));
        for line in lines {
            let frames: Vec<Value> = serde_json::from_str(line).map_err(wrong)?;
            for frame in frames.iter().filter_map(Value::as_array) {
                let part = |index: usize| frame.get(index).and_then(Value::as_str);
                let Some(key) = part(6).and_then(|tag| tag.strip_prefix("losos@")) else {
                    continue;
                };
                if let Some(answer) = part(2) {
                    let answer = serde_json::from_str(answer).map_err(wrong)?;
                    answers.entry(key.to_owned()).or_insert(answer);
                }
            }
        }
        Ok(answers)
    }
}
