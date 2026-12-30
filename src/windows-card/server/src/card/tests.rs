mod little;

use std::sync::mpsc::channel;

use windows_card_protocol::{Answer, Ask, FromPc, Submission, ToPc, Use};

use little::{program, server};

const fn ask(size: u64) -> Ask {
    Ask::Allocate {
        usage: Use::Card,
        size,
    }
}

#[test]
fn memory_goes_to_the_pc_before_the_program() {
    let (mut card, heard, little) = server();
    let (program, answered) = program(&mut card, &heard);
    card.ask(program, ask(5 << 20));
    let Ok(ToPc::Section { section, cookies }) = heard.try_recv() else {
        panic!("the PC was not asked for the section");
    };
    assert_eq!(cookies.len(), 3);
    answered.try_recv().unwrap_err();
    card.hear(FromPc::Placed {
        section,
        found: true,
    });
    // The program does not see how its memory was found.
    assert_eq!(little.marks.borrow()[&0], [[0; 16]; 3]);
    let Ok(ToPc::Allocate { resource, .. }) = heard.try_recv() else {
        panic!("the PC was not told of the memory");
    };
    let answer = Answer::Allocated {
        resource,
        section: 100,
        offset: 0,
    };
    assert_eq!(answered.try_recv(), Ok(answer));

    card.ask(program, Ask::Free { resource });
    card.ask(program, Ask::Free { resource });
    assert_eq!(heard.try_recv(), Ok(ToPc::Free { program, resource }));
    heard.try_recv().unwrap_err();
    // Only the card knows when it is done with it.
    card.hear(FromPc::Freed { program, resource });
    assert_eq!(heard.try_recv(), Ok(ToPc::Drop { section }));
}

#[test]
fn a_program_that_ends_leaves_nothing() {
    let (mut card, heard, _) = server();
    let (number, answered) = program(&mut card, &heard);
    card.ask(number, ask(1));
    let Ok(ToPc::Section { section, .. }) = heard.try_recv() else {
        panic!("the PC was not asked for the section");
    };
    card.gone(number);
    assert!(answered.recv().is_err());
    assert_eq!(heard.try_recv(), Ok(ToPc::Close { program: number }));
    card.hear(FromPc::Placed {
        section,
        found: true,
    });
    assert_eq!(heard.try_recv(), Ok(ToPc::Drop { section }));
    assert!(card.clients.is_empty() && card.waiting.is_empty());
}

#[test]
fn a_program_cannot_free_what_is_anothers() {
    let (mut card, heard, _) = server();
    let (first, _answered) = program(&mut card, &heard);
    let (second, _answered) = program(&mut card, &heard);
    card.ask(first, ask(1));
    let Ok(ToPc::Section { section, .. }) = heard.try_recv() else {
        panic!("the PC was not asked for the section");
    };
    card.hear(FromPc::Placed {
        section,
        found: true,
    });
    let Ok(ToPc::Allocate { resource, .. }) = heard.try_recv() else {
        panic!("the PC was not told of the memory");
    };
    card.ask(second, Ask::Free { resource });
    heard.try_recv().unwrap_err();
}

#[test]
fn what_does_not_fit_is_refused() {
    let (mut card, heard, _) = server();
    let (program, answered) = program(&mut card, &heard);
    for size in [0, 600 << 20, u64::MAX] {
        card.ask(program, ask(size));
        let none = Answer::Allocated {
            resource: 0,
            section: 0,
            offset: 0,
        };
        assert_eq!(answered.try_recv(), Ok(none));
    }
    heard.try_recv().unwrap_err();
}

#[test]
fn a_pc_that_starts_anew_ends_every_program() {
    let (mut card, heard, _) = server();
    let (number, answered) = program(&mut card, &heard);
    card.hear(FromPc::Hello { number: 0 });
    assert!(answered.recv().is_err());
    assert!(matches!(heard.try_recv(), Ok(ToPc::Hello { .. })));
    card.ask(number, Ask::Submit(Submission::new(0, None, Vec::new())));
    heard.try_recv().unwrap_err();
    // Until it answers, a program draws without the card.
    let (answers, answered) = channel();
    let program = card.come((), answers);
    card.ask(program, Ask::Open("game.exe".into()));
    let refused = Answer::Opened {
        rings: 0,
        abilities: Vec::new(),
    };
    assert_eq!(answered.try_recv(), Ok(refused));
}
