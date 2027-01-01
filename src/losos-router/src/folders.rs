//! Every place that has files of an app or a system.

use std::{path::PathBuf, thread};

use losos_words::t;

use crate::{mount::Mount, places::Places, system::System};

/// One of them, as Files lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Folder {
    /// What `losos-router files` takes to open it.
    key: String,
    name: String,
    /// Where it is, unless that is only so once it is opened.
    path: Option<PathBuf>,
}

impl Folder {
    fn new(key: &str, name: &str, path: Option<PathBuf>) -> Self {
        Self {
            key: key.to_owned(),
            name: name.to_owned(),
            path,
        }
    }

    /// The person's own folders of apps that keep their files apart, with the
    /// keys and names they go by.
    fn plain(places: &Places) -> [Self; 3] {
        let data = places.own_data();
        let folder = |key, name, path| Self::new(key, name, Some(path));
        [
            folder("flatpak", t!("App Data"), places.home().join(".var/app")),
            folder(
                "downloads",
                t!("Downloaded Apps"),
                data.join("losos-app-machine"),
            ),
            folder("terminal", t!("Terminal"), data.join("losos-terminal/home")),
        ]
    }

    /// The ones there are.
    pub fn all(places: &Places) -> Vec<Self> {
        let found = thread::scope(|all| {
            let asked: Vec<_> = System::all()
                .into_iter()
                .map(|system| all.spawn(move || Self::of(system, places)))
                .collect();
            let ended = asked.into_iter().map(thread::ScopedJoinHandle::join);
            ended
                .filter_map(|one| one.ok().flatten())
                .collect::<Vec<_>>()
        });
        let is_there = |one: &Self| one.path.as_ref().is_some_and(|path| path.is_dir());
        let plain = Self::plain(places).into_iter().filter(is_there);
        found.into_iter().chain(plain).collect()
    }

    fn of(system: System, places: &Places) -> Option<Self> {
        if !system.is_there(places) {
            return None;
        }
        let path = system.folder(places).or_else(|| {
            let mount = Mount::of(system, places);
            mount.is_on().then(|| mount.folder().to_owned())
        });
        Some(Self::new(system.key(), system.name(), path))
    }

    /// Where the one called `key` is, which is opened if need be.
    pub fn open(key: &str, places: &Places) -> Result<PathBuf, String> {
        if let Some(plain) = Self::plain(places).into_iter().find(|one| one.key == key) {
            return plain.path.ok_or_else(|| format!("{key} has no folder"));
        }
        let system = System::named(key).ok_or_else(|| format!("there is no {key}"))?;
        if let Some(folder) = system.folder(places) {
            return Ok(folder);
        }
        let mount = Mount::of(system, places);
        mount.turn_on()?;
        Ok(mount.folder().to_owned())
    }

    /// As `losos-router systems` prints it.
    pub fn line(&self) -> String {
        let path = self.path.as_ref();
        let path = path.map_or_else(String::new, |path| path.display().to_string());
        format!("{}\t{}\t{path}", self.key, self.name)
    }
}

#[cfg(test)]
mod tests;
