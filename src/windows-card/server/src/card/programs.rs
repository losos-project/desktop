//! Programs that come, ask and go.

use std::sync::mpsc::Sender;

use windows_card_protocol::{Answer, Ask, Submission, ToPc};

use super::Card;
use crate::client::Client;
use crate::machine::Machine;

impl<M: Machine> Card<M> {
    /// A program has come. Its number.
    pub fn come(&mut self, program: M::Program, answers: Sender<Answer>) -> u32 {
        let number = self.number();
        self.clients.insert(number, Client::new(program, answers));
        number
    }

    /// A program has ended, or is sent away.
    pub fn gone(&mut self, number: u32) {
        let Some(client) = self.clients.get_mut(&number) else {
            return;
        };
        client.leave();
        self.tell(ToPc::Close { program: number });
        self.tidy(number);
    }

    /// Lets go of the memory of a program that is gone, once the card has.
    pub(super) fn tidy(&mut self, number: u32) {
        let used = self
            .resources
            .values()
            .any(|resource| resource.client == number)
            || self
                .waiting
                .values()
                .any(|waiting| waiting.client == number);
        if !used
            && let Some(client) = self.clients.get(&number)
            && client.is_gone()
        {
            for section in client.heap().numbers() {
                self.tell(ToPc::Drop { section });
            }
            self.clients.remove(&number);
        }
    }

    /// A program asks for something.
    pub fn ask(&mut self, number: u32, ask: Ask) {
        let Some(client) = self.clients.get(&number) else {
            return;
        };
        match ask {
            Ask::Open(name) if self.greeted.is_none() && self.pc.is_some() => {
                self.tell(ToPc::Open {
                    program: number,
                    name,
                });
            }
            Ask::Open(_) => client.answer(Answer::Opened {
                rings: 0,
                abilities: Vec::new(),
            }),
            // Before the PC said yes, there is nothing to have.
            _ if !client.is_open() => {}
            Ask::Allocate { usage, size } => {
                if !self.allocate(number, usage, size) {
                    self.refuse(number);
                }
            }
            Ask::Free { resource } => self.free(number, resource),
            Ask::Submit(submission) => self.submit(number, submission),
        }
    }

    fn submit(&self, program: u32, submission: Submission) {
        self.tell(ToPc::Submit {
            program,
            submission,
        });
    }
}
