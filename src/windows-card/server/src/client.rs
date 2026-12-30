use std::io;
use std::sync::mpsc::Sender;

use windows_card_protocol::{Answer, Place};

use crate::heap::Heap;
use crate::machine::Machine;

/// A program that draws with the card.
pub struct Client<M: Machine> {
    program: M::Program,
    heap: Heap<M::Section>,
    /// The way back to it. Its pipe closes when this is gone.
    answers: Option<Sender<Answer>>,
    /// The PC has given it the card.
    open: bool,
    /// It ended, and the card may still have its memory.
    gone: bool,
}

impl<M: Machine> Client<M> {
    pub const fn new(program: M::Program, answers: Sender<Answer>) -> Self {
        Self {
            program,
            heap: Heap::new(),
            answers: Some(answers),
            open: false,
            gone: false,
        }
    }

    pub const fn heap(&self) -> &Heap<M::Section> {
        &self.heap
    }

    pub const fn heap_mut(&mut self) -> &mut Heap<M::Section> {
        &mut self.heap
    }

    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub const fn is_gone(&self) -> bool {
        self.gone
    }

    /// The PC's answer to its first question. Without abilities it is no.
    pub fn opened(&mut self, rings: u32, abilities: Vec<u8>) {
        self.open = !abilities.is_empty();
        self.answer(Answer::Opened { rings, abilities });
    }

    /// Room for `size` bytes, and the number that the program has its section
    /// by. None if no section has room.
    pub fn take(&mut self, machine: &M, size: u64) -> Option<io::Result<(Place, u64)>> {
        let (place, section) = self.heap.take(size)?;
        let shared = machine.share(section, &self.program);
        if shared.is_err() {
            self.heap.put_back(place);
        }
        Some(shared.map(|theirs| (place, theirs)))
    }

    pub fn answer(&self, answer: Answer) {
        if let Some(answers) = &self.answers {
            // A program that has just ended is told by its pipe's reader.
            let _ = answers.send(answer);
        }
    }

    /// Closes its pipe.
    pub fn send_away(&mut self) {
        self.answers = None;
    }

    /// It ended.
    pub fn leave(&mut self) {
        self.gone = true;
        self.send_away();
    }
}
