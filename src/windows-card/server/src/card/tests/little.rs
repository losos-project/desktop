use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use windows_card_protocol::{Answer, Ask, Cookie, FromPc, ToPc};

use crate::card::Card;
use crate::machine::Machine;

/// Windows with little memory. A section is its number, by which `marks`
/// has what was last written into it.
#[derive(Clone, Default)]
pub struct Little {
    pub marks: Rc<RefCell<BTreeMap<u32, Vec<Cookie>>>>,
}

impl Machine for Little {
    type Section = u32;
    type Program = ();

    fn section(&self, size: u64) -> io::Result<u32> {
        let mut marks = self.marks.borrow_mut();
        let number = u32::try_from(marks.len()).unwrap();
        let pages = usize::try_from(size >> 21).unwrap();
        marks.insert(number, vec![[0; 16]; pages]);
        Ok(number)
    }

    fn mark(&self, section: &u32, cookies: &[Cookie]) -> io::Result<()> {
        let mut marks = self.marks.borrow_mut();
        let pages = marks.get_mut(section).unwrap();
        for (page, cookie) in pages.iter_mut().zip(cookies) {
            *page = *cookie;
        }
        Ok(())
    }

    fn share(&self, section: &u32, (): &()) -> io::Result<u64> {
        Ok(100 + u64::from(*section))
    }

    fn left(&self) -> io::Result<u64> {
        Ok(1 << 30)
    }

    fn random(&self) -> io::Result<Cookie> {
        Ok([7; 16])
    }
}

/// A server that the PC has greeted, and what the PC hears.
pub fn server() -> (Card<Little>, Receiver<ToPc>, Little) {
    let little = Little::default();
    let mut card = Card::new(little.clone());
    let (pc, heard) = channel();
    card.connected(pc);
    let Ok(ToPc::Hello { number }) = heard.try_recv() else {
        panic!("the PC was not greeted");
    };
    card.hear(FromPc::Hello { number });
    (card, heard, little)
}

/// A program with the card.
pub fn program(card: &mut Card<Little>, heard: &Receiver<ToPc>) -> (u32, Receiver<Answer>) {
    let (answers, answered): (Sender<Answer>, _) = channel();
    let program = card.come((), answers);
    card.ask(program, Ask::Open("game.exe".into()));
    assert!(matches!(heard.try_recv(), Ok(ToPc::Open { .. })));
    card.hear(FromPc::Opened {
        program,
        rings: 64,
        abilities: vec![1],
    });
    assert!(matches!(
        answered.try_recv(),
        Ok(Answer::Opened { rings: 64, .. })
    ));
    (program, answered)
}
