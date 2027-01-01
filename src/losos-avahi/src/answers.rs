//! What looks for the answers to one question and tells them.

use std::collections::BTreeSet;

use serde::Serialize;
use zbus::{blocking::Connection, zvariant::DynamicType};

use crate::{
    call::Sought,
    question::{Kind, Reach},
    record::Record,
    resolved::Resolved,
    rhythm::Rhythm,
    service::Service,
    wait::Wait,
};

/// The object that stands for a question, and whom it tells.
pub struct Answers {
    bus: Connection,
    resolved: Resolved,
    client: String,
    path: String,
}

impl Answers {
    /// Of `resolved`, for the object at `path` of the program `client`.
    pub fn of(resolved: &Resolved, bus: &Connection, client: &str, path: &str) -> Self {
        Self {
            bus: bus.clone(),
            resolved: resolved.clone(),
            client: client.to_owned(),
            path: path.to_owned(),
        }
    }

    /// Tells who has services of `kind`, who is new and who has left, for as
    /// long as that is wanted.
    pub fn browse(&self, kind: &Kind, reach: Reach, wait: &Wait) -> zbus::Result<()> {
        let tell = |signal, (card, name): &(i32, String)| {
            let flags = Service::heard_over_multicast();
            let said = (*card, reach.protocol(), name, kind.as_str(), "local", flags);
            self.tell("ServiceBrowser", signal, &said)
        };
        let mut rhythm = Rhythm::default();
        let mut known = BTreeSet::new();
        let mut settled = false;
        loop {
            if rhythm.asks() {
                self.resolved.ask(kind, reach)?;
            }
            let heard = self.resolved.heard(kind, reach);
            let heard = heard
                .iter()
                .filter_map(|record| Some((record.card(), record.service()?)));
            let here: BTreeSet<_> = heard.collect();
            for new in here.difference(&known) {
                tell("ItemNew", new)?;
            }
            for gone in known.difference(&here) {
                tell("ItemRemove", gone)?;
            }
            known = here;
            if !settled && rhythm.is_settled() {
                settled = true;
                self.tell("ServiceBrowser", "AllForNow", &())?;
            }
            if !wait.is_wanted_after(rhythm.next()) {
                return Ok(());
            }
        }
    }

    /// Tells once what there is to `name`.
    pub fn records(&self, name: &str, number: u16, reach: Reach) -> zbus::Result<()> {
        let flags = Service::heard_over_multicast();
        let (internet, protocol) = (1_u16, reach.protocol());
        let records: Vec<Record> = self.resolved.about(name, number, reach);
        for record in records {
            let (card, said) = (record.card(), record.said());
            let said = (card, protocol, name, internet, number, said, flags);
            self.tell("RecordBrowser", "ItemNew", &said)?;
        }
        self.tell("RecordBrowser", "AllForNow", &())
    }

    /// Tells once where a service is.
    pub fn place(&self, sought: &Sought) -> zbus::Result<()> {
        match self.resolved.place(sought) {
            Ok(answer) => self.tell("ServiceResolver", "Found", &answer),
            Err(refusal) => self.tell("ServiceResolver", "Failure", &refusal.name()),
        }
    }

    fn tell<Said>(&self, what: &str, signal: &str, said: &Said) -> zbus::Result<()>
    where
        Said: Serialize + DynamicType,
    {
        let interface = format!("org.freedesktop.Avahi.{what}");
        let client = Some(self.client.as_str());
        self.bus
            .emit_signal(client, self.path.as_str(), interface.as_str(), signal, said)
    }
}
