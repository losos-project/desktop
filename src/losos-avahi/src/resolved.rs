//! This computer's systemd-resolved, which asks the local network.

use zbus::blocking::{Connection, Proxy};

use crate::{
    call::Sought,
    error::Refusal,
    question::{Kind, Reach},
    record::Record,
    service::{Answer, Service},
};

/// A card, a class, a kind and the record.
type Found = (i32, u16, u16, Vec<u8>);

/// Priority, weight, port, computer, its addresses, and its canonical name.
type Place = (u16, u16, u16, String, Vec<(i32, i32, Vec<u8>)>, String);

/// Places, what the service says of itself, its name, kind and domain.
type Placed = (Vec<Place>, Vec<Vec<u8>>, String, String, String, u64);

/// What DNS and resolved have numbers for.
#[repr(u16)]
enum Number {
    Internet = 1,
    Pointer = 12,
}

/// The bits that say where an answer may come from.
#[repr(u64)]
enum From {
    TheNetwork = 1 << 12,
    Memory = 1 << 15,
}

#[derive(Clone, Debug)]
pub struct Resolved {
    manager: Proxy<'static>,
}

impl Resolved {
    pub fn on(bus: &Connection) -> zbus::Result<Self> {
        let manager = Proxy::new(
            bus,
            "org.freedesktop.resolve1",
            "/org/freedesktop/resolve1",
            "org.freedesktop.resolve1.Manager",
        )?;
        Ok(Self { manager })
    }

    /// Has the network asked who has services of `kind`. Nobody waits for
    /// this: resolved remembers every answer, and ends at the first one.
    pub fn ask(&self, kind: &Kind, reach: Reach) -> zbus::Result<()> {
        let question = Self::pointers(kind, reach, From::TheNetwork);
        self.manager.call_noreply("ResolveRecord", &question)
    }

    /// Who answered that, as far as resolved remembers.
    pub fn heard(&self, kind: &Kind, reach: Reach) -> Vec<Record> {
        self.records(&Self::pointers(kind, reach, From::Memory))
    }

    /// What there is to one name.
    pub fn about(&self, name: &str, number: u16, reach: Reach) -> Vec<Record> {
        let class = Number::Internet as u16;
        self.records(&(reach.card(), name.to_owned(), class, number, reach.flags()))
    }

    /// Where a service is, and what it says of itself.
    pub fn place(&self, sought: &Sought) -> Result<Answer, Refusal> {
        let answer: zbus::Result<Placed> = self.manager.call("ResolveService", &sought.question());
        let (places, text, ..) = answer.map_err(|error| {
            tracing::debug!(%error, name = sought.name(), "no such service");
            Refusal::Silence
        })?;
        let (_, _, port, computer, addresses, _) =
            places.into_iter().next().ok_or(Refusal::Silence)?;
        let service = Service::new(computer, port, &addresses, text);
        Ok(service
            .ok_or(Refusal::Silence)?
            .answer(sought.name(), sought.kind().as_str()))
    }

    fn pointers(kind: &Kind, reach: Reach, from: From) -> (i32, String, u16, u16, u64) {
        (
            reach.card(),
            kind.name(),
            Number::Internet as u16,
            Number::Pointer as u16,
            reach.flags() | from as u64,
        )
    }

    fn records(&self, question: &(i32, String, u16, u16, u64)) -> Vec<Record> {
        let answer: zbus::Result<(Vec<Found>, u64)> = self.manager.call("ResolveRecord", question);
        // Nobody having answered is an error for resolved too.
        let (found, _) = answer
            .inspect_err(|error| tracing::debug!(%error, name = question.1, "nothing"))
            .unwrap_or_default();
        found
            .into_iter()
            .filter_map(|(card, .., record)| Record::read(card, &record))
            .collect()
    }
}
