// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! Reading Google Play's JSON, which has positions where names would be.

use serde_json::Value;

/// A value somewhere in an answer, or nothing there.
#[derive(Clone, Copy)]
pub struct Dig<'a>(Option<&'a Value>);

impl<'a> Dig<'a> {
    pub fn of(answer: Option<&'a Value>) -> Self {
        Self(answer)
    }

    pub fn at(self, path: &[usize]) -> Self {
        let found = |start| {
            path.iter()
                .try_fold(start, |value, index| Self::field(value, *index))
        };
        Self(self.0.and_then(found))
    }

    /// A list can end in an object that holds the fields that are far
    /// apart, by number and counted from one.
    fn field(value: &'a Value, index: usize) -> Option<&'a Value> {
        let list = value.as_array()?;
        match list.last()? {
            Value::Object(sparse) if index >= list.len() - 1 => {
                sparse.get(&(index + 1).to_string())
            }
            _ => list.get(index),
        }
    }

    pub fn text(self, path: &[usize]) -> &'a str {
        self.at(path).0.and_then(Value::as_str).unwrap_or_default()
    }

    pub fn number(self, path: &[usize]) -> Option<f64> {
        self.at(path).0?.as_f64()
    }

    pub fn list(self, path: &[usize]) -> impl Iterator<Item = Dig<'a>> {
        self.at(path)
            .0
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|value| Dig(Some(value)))
    }
}
