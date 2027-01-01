//! The programs that have questions open, and the objects that stand for them.

use std::collections::{HashMap, hash_map::Entry};

use crate::{
    error::Refusal,
    wait::{Wait, Wanted},
};

/// How much there may be at once.
#[repr(usize)]
enum Most {
    Programs = 64,
    /// CUPS has one open for each printer it finds.
    Questions = 512,
}

/// One program, by the number in its objects' paths.
#[derive(Debug)]
struct Client {
    number: u32,
    made: u32,
    open: HashMap<String, Wanted>,
}

/// All of them, by their names on the bus.
#[derive(Debug, Default)]
pub struct Clients {
    made: u32,
    here: HashMap<String, Client>,
}

impl Clients {
    /// Makes an object such as `/Client1/ServiceBrowser2` for the program
    /// `name`, and what its answers are looked for with.
    pub fn open(&mut self, name: &str, what: &str) -> Result<(String, Wait), Refusal> {
        let crowded = self.here.len() >= Most::Programs as usize;
        let client = match self.here.entry(name.to_owned()) {
            Entry::Occupied(client) => client.into_mut(),
            Entry::Vacant(_) if crowded => return Err(Refusal::TooMany),
            Entry::Vacant(place) => {
                self.made += 1;
                place.insert(Client {
                    number: self.made,
                    made: 0,
                    open: HashMap::new(),
                })
            }
        };
        if client.open.len() >= Most::Questions as usize {
            return Err(Refusal::TooMany);
        }
        client.made += 1;
        let path = format!("/Client{}/{what}{}", client.number, client.made);
        let (wanted, wait) = Wait::new();
        client.open.insert(path.clone(), wanted);
        Ok((path, wait))
    }

    /// Whether the program `name` has the object at `path`.
    pub fn has(&self, name: &str, path: &str) -> bool {
        let client = self.here.get(name);
        client.is_some_and(|client| client.open.contains_key(path))
    }

    /// Ends one of a program's questions.
    pub fn free(&mut self, name: &str, path: &str) -> Result<(), Refusal> {
        let client = self.here.get_mut(name);
        let wanted = client.and_then(|client| client.open.remove(path));
        wanted.map(drop).ok_or(Refusal::Object)
    }

    /// Ends all of them, for the program has left the bus.
    pub fn forget(&mut self, name: &str) {
        self.here.remove(name);
    }
}
