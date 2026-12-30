mod memory;
mod programs;

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;

use windows_card_protocol::{Answer, FromPc, Place, ToPc, Use};

use crate::client::Client;
use crate::machine::Machine;

/// All programs that draw with the card, and the PC that has it. What is
/// said goes into channels, so nothing here waits.
pub struct Card<M: Machine> {
    machine: M,
    /// The way to the PC while the port is open.
    pc: Option<Sender<ToPc>>,
    /// The number of the last `Hello`, until the PC has answered it.
    greeted: Option<u32>,
    clients: BTreeMap<u32, Client<M>>,
    resources: BTreeMap<u32, Resource>,
    /// Sections that the PC still looks for, and what they were made for.
    waiting: BTreeMap<u32, Waiting<M>>,
    last: u32,
}

/// Memory that a program has.
#[derive(Clone, Copy)]
struct Resource {
    client: u32,
    place: Place,
    freed: bool,
}

struct Waiting<M: Machine> {
    client: u32,
    section: M::Section,
    usage: Use,
    size: u64,
}

impl<M: Machine> Card<M> {
    pub const fn new(machine: M) -> Self {
        Self {
            machine,
            pc: None,
            greeted: None,
            clients: BTreeMap::new(),
            resources: BTreeMap::new(),
            waiting: BTreeMap::new(),
            last: 0,
        }
    }

    /// A number that nothing has: not a program, a section nor memory. They
    /// share their numbers, and virglrenderer's end at `i32::MAX`.
    fn number(&mut self) -> u32 {
        loop {
            self.last = self.last % i32::MAX.cast_unsigned() + 1;
            let last = self.last;
            let taken = self.clients.contains_key(&last)
                || self.resources.contains_key(&last)
                || self.waiting.contains_key(&last)
                || self.clients.values().any(|client| client.heap().has(last));
            if !taken {
                return last;
            }
        }
    }

    fn tell(&self, message: ToPc) {
        if let Some(pc) = &self.pc {
            // A port that closed is told by its reader.
            let _ = pc.send(message);
        }
    }

    fn greet(&mut self) {
        let number = self.number();
        self.greeted = Some(number);
        self.tell(ToPc::Hello { number });
    }

    /// The port to the PC is open.
    pub fn connected(&mut self, pc: Sender<ToPc>) {
        self.disconnected();
        self.pc = Some(pc);
        self.greet();
    }

    /// The PC is gone. Every program loses the card, which ends its pipe,
    /// and Windows gets its memory back.
    pub fn disconnected(&mut self) {
        self.pc = None;
        self.forget();
    }

    fn forget(&mut self) {
        self.clients.clear();
        self.resources.clear();
        self.waiting.clear();
    }

    /// The PC says something.
    pub fn hear(&mut self, message: FromPc) {
        if let FromPc::Hello { number } = message {
            if number == 0 {
                self.forget();
                self.greet();
            } else if self.greeted == Some(number) {
                self.greeted = None;
            }
            return;
        }
        // Until the PC has answered, what it says is for an earlier server.
        if self.greeted.is_some() {
            return;
        }
        match message {
            FromPc::Hello { .. } => {}
            FromPc::Opened {
                program,
                rings,
                abilities,
            } => {
                if let Some(client) = self.clients.get_mut(&program) {
                    client.opened(rings, abilities);
                }
            }
            FromPc::Placed { section, found } => self.placed(section, found),
            FromPc::Freed { resource, .. } => self.freed(resource),
            FromPc::Retired {
                program,
                ring,
                fence,
            } => {
                if let Some(client) = self.clients.get(&program) {
                    client.answer(Answer::Retired { ring, fence });
                }
            }
            FromPc::Lost { program } => {
                if let Some(client) = self.clients.get_mut(&program) {
                    client.send_away();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
