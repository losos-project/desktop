//! Which app opens a type of file: what the person chose, what LosOS comes
//! with, then what the apps say.

use std::{fs, io, path::PathBuf};

use crate::{
    entry::{Entries, Entry},
    places::Places,
    types::Types,
};

/// The lists of choices, the person's own first (`mimeapps.list`).
#[derive(Clone, Debug)]
pub struct Choices {
    lists: Vec<String>,
}

impl Choices {
    pub fn made(places: &Places) -> Self {
        let config = places.config().iter().map(PathBuf::clone);
        let data = places.data().iter().map(|data| data.join("applications"));
        let lists = config
            .chain(data)
            .map(|folder| folder.join("mimeapps.list"));
        Self {
            lists: lists
                .filter_map(|list| fs::read_to_string(list).ok())
                .collect(),
        }
    }

    /// The apps that a list has for `kind` under `heading`.
    fn listed<'a>(list: &'a str, heading: &str, kind: &str) -> impl Iterator<Item = &'a str> {
        let line = list
            .lines()
            .map(str::trim)
            .skip_while(|line| *line != heading)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
            .find(|(one, _)| one.trim() == kind);
        let apps = line.map_or("", |(_, apps)| apps);
        apps.split(';').map(str::trim).filter(|app| !app.is_empty())
    }

    /// The apps that open `kind`, best first.
    pub fn apps<'a>(&self, kind: &str, types: &Types, entries: &'a Entries) -> Vec<&'a Entry> {
        let mut found: Vec<&Entry> = Vec::new();
        let line = types.line_of(kind);
        // As the standard says: a choice counts when the app opens the type.
        let is_opener = |entry: &&Entry| {
            line.iter()
                .any(|one| entry.opens(one) || self.is_listed("[Added Associations]", one, entry))
        };
        // Any text is text, and an app that opens text shows it as it is. A
        // document that is a zip inside is no such thing to an archiver.
        let is_near = |one: &&String| *one == &line[0] || one.as_str() == "text/plain";
        let near: Vec<&String> = line.iter().filter(is_near).collect();
        let far: Vec<&String> = line.iter().filter(|one| !is_near(one)).collect();
        for kinds in [near, far] {
            let mut add = |entry: &'a Entry| {
                if !found.contains(&entry) && !self.is_listed("[Removed Associations]", kind, entry)
                {
                    found.push(entry);
                }
            };
            for kind in &kinds {
                for heading in ["[Default Applications]", "[Added Associations]"] {
                    for list in &self.lists {
                        let apps = Self::listed(list, heading, kind);
                        let apps = apps.filter_map(|id| entries.find(id));
                        apps.filter(is_opener).for_each(&mut add);
                    }
                }
                // Apps of this desktop start at once and keep the file here.
                for is_away in [false, true] {
                    let opens =
                        |entry: &&Entry| entry.system().is_some() == is_away && entry.opens(kind);
                    entries.all().filter(opens).for_each(&mut add);
                }
            }
        }
        found
    }

    fn is_listed(&self, heading: &str, kind: &str, entry: &Entry) -> bool {
        let mut lists = self.lists.iter();
        lists.any(|list| Self::listed(list, heading, kind).any(|id| id == entry.id()))
    }

    /// Has `kind` opened by the app `id` from now on, in the list that every
    /// desktop program reads.
    pub fn choose(places: &Places, kind: &str, id: &str) -> io::Result<()> {
        fs::create_dir_all(places.own_config())?;
        let list = places.own_config().join("mimeapps.list");
        // A list that is a link stays one, whatever keeps the real one.
        let list = fs::canonicalize(&list).unwrap_or(list);
        let text = match fs::read_to_string(&list) {
            Ok(text) => text,
            Err(why) if why.kind() == io::ErrorKind::NotFound => String::new(),
            Err(why) => return Err(why),
        };
        let new = list.with_extension("list.new");
        fs::write(&new, Self::with(&text, kind, id))?;
        fs::rename(&new, list)
    }

    /// `text` with this one choice changed.
    fn with(text: &str, kind: &str, id: &str) -> String {
        let heading = "[Default Applications]";
        let choice = format!("{kind}={id}");
        let mut lines = Vec::new();
        let (mut is_inside, mut is_done) = (false, false);
        for line in text.lines() {
            let is_same = line
                .split_once('=')
                .is_some_and(|(one, _)| one.trim() == kind);
            if line.trim().starts_with('[') {
                is_inside = line.trim() == heading;
            }
            if is_inside && is_same {
                continue;
            }
            lines.push(line);
            if line.trim() == heading && !is_done {
                lines.push(&choice);
                is_done = true;
            }
        }
        if !is_done {
            lines.extend([heading, &choice]);
        }
        lines.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests;
