//! Which program asks.

use std::{fs, io::ErrorKind};

use losos_asking::{AppId, Installations, KeyFile, Question};
use losos_words::t;
use zbus::{
    blocking::{Connection, fdo::DBusProxy},
    names::UniqueName,
};

use crate::problem::Problem;

/// Where a request came from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Origin {
    /// A program of the person's own, such as Files.
    Person,
    /// A Flatpak app.
    App(AppId),
}

impl Origin {
    /// Who has the name `peer` on the bus. Flatpak puts `/.flatpak-info` at
    /// the root of what an app sees, and of the proxy that stands for it
    /// here, and the app cannot change it.
    pub fn of(bus: &Connection, peer: &UniqueName) -> Result<Self, Problem> {
        let process = DBusProxy::new(bus)
            .and_then(|bus| Ok(bus.get_connection_unix_process_id(peer.clone().into())?))
            .map_err(|_| Problem::Asker)?;
        match fs::read_to_string(format!("/proc/{process}/root/.flatpak-info")) {
            Ok(info) => Self::in_sandbox(&info).ok_or(Problem::Asker),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::Person),
            Err(_) => Err(Problem::Asker),
        }
    }

    fn in_sandbox(info: &str) -> Option<Self> {
        let info = KeyFile::parse(info);
        let name = info.get("Application", "name")?;
        AppId::new(name.as_ref()).map(Self::App)
    }

    /// The question with who asks it, if that is an app.
    pub fn sign(&self, question: Question, installed: &Installations) -> Question {
        let Self::App(app) = self else {
            return question;
        };
        let id = app.as_str();
        let name = installed.name(app).unwrap_or_else(|| id.to_owned());
        question.from_app(id, t!("%{name} (%{id}) asks for this.", name, id))
    }
}

#[cfg(test)]
mod tests;
