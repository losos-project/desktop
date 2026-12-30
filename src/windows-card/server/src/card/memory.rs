//! Memory that programs share with the card.

use windows_card_protocol::{Answer, Page, ToPc, Use};

use super::{Card, Resource, Waiting};
use crate::heap::Heap;
use crate::machine::Machine;

/// Memory that no program gets.
#[repr(u64)]
enum Kept {
    /// What Windows keeps for itself, whatever a program asks for.
    Windows = 512 << 20,
}

impl<M: Machine> Card<M> {
    pub(super) fn free(&mut self, client: u32, number: u32) {
        if let Some(resource) = self.resources.get_mut(&number)
            && resource.client == client
            && !resource.freed
        {
            resource.freed = true;
            self.tell(ToPc::Free {
                program: client,
                resource: number,
            });
        }
    }

    pub(super) fn refuse(&self, number: u32) {
        if let Some(client) = self.clients.get(&number) {
            client.answer(Answer::Allocated {
                resource: 0,
                section: 0,
                offset: 0,
            });
        }
    }

    /// False if there is no memory. If a new section is needed, the answer
    /// comes when the PC has found it.
    pub(super) fn allocate(&mut self, number: u32, usage: Use, size: u64) -> bool {
        let Some(size) = size.checked_next_multiple_of(4096).filter(|&size| size > 0) else {
            return false;
        };
        if let Some(done) = self.hand_out(number, usage, size) {
            return done;
        }
        let Ok(left) = self.machine.left() else {
            return false;
        };
        if left.saturating_sub(Kept::Windows as u64) < size {
            return false;
        }
        let whole = Heap::<M::Section>::section_for(size);
        let made = self.machine.section(whole).and_then(|section| {
            let cookies = (0..whole / Page::Large.bytes())
                .map(|_| self.machine.random())
                .collect::<Result<Vec<_>, _>>()?;
            self.machine.mark(&section, &cookies)?;
            Ok((section, cookies))
        });
        let Ok((section, cookies)) = made else {
            return false;
        };
        let new = self.number();
        self.waiting.insert(
            new,
            Waiting {
                client: number,
                section,
                usage,
                size,
            },
        );
        self.tell(ToPc::Section {
            section: new,
            cookies,
        });
        true
    }

    /// Gives a program a part of a section that it has. None if none has
    /// room, false if the program cannot be given it.
    fn hand_out(&mut self, number: u32, usage: Use, size: u64) -> Option<bool> {
        let resource = self.number();
        let client = self.clients.get_mut(&number)?;
        let Ok((place, theirs)) = client.take(&self.machine, size)? else {
            return Some(false);
        };
        self.resources.insert(
            resource,
            Resource {
                client: number,
                place,
                freed: false,
            },
        );
        // Before the program can name it in its commands.
        self.tell(ToPc::Allocate {
            program: number,
            resource,
            usage,
            place,
        });
        if let Some(client) = self.clients.get(&number) {
            client.answer(Answer::Allocated {
                resource,
                section: theirs,
                offset: place.offset(),
            });
        }
        Some(true)
    }

    pub(super) fn placed(&mut self, number: u32, found: bool) {
        let Some(waiting) = self.waiting.remove(&number) else {
            return;
        };
        let blank: Vec<_> = vec![[0; 16]; 1 << 16];
        let clean = found && self.machine.mark(&waiting.section, &blank).is_ok();
        let Some(client) = self.clients.get_mut(&waiting.client).filter(|_| clean) else {
            self.tell(ToPc::Drop { section: number });
            self.refuse(waiting.client);
            self.tidy(waiting.client);
            return;
        };
        let whole = Heap::<M::Section>::section_for(waiting.size);
        client.heap_mut().add(number, waiting.section, whole);
        if client.is_gone() {
            self.tidy(waiting.client);
        } else if self.hand_out(waiting.client, waiting.usage, waiting.size) != Some(true) {
            self.refuse(waiting.client);
        }
    }

    pub(super) fn freed(&mut self, number: u32) {
        let Some(resource) = self.resources.remove(&number) else {
            return;
        };
        if let Some(client) = self.clients.get_mut(&resource.client)
            && let Some(section) = client.heap_mut().put_back(resource.place)
        {
            self.tell(ToPc::Drop { section });
        }
        self.tidy(resource.client);
    }
}
