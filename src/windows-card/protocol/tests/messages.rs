//! Every message comes out as it went in, however it arrives.

use std::fmt::Debug;
use std::num::NonZeroU64;

use windows_card_protocol::{
    Answer, Ask, Frames, FromPc, Limit, Message, Place, Submission, ToPc, Use,
};

fn survives<M: Message + Debug + PartialEq>(messages: &[M]) {
    let bytes: Vec<u8> = messages.iter().flat_map(Message::encode).collect();
    for step in [1, 7, bytes.len()] {
        let mut frames = Frames::new(Limit::Pc);
        let mut out: Vec<M> = Vec::new();
        for piece in bytes.chunks(step) {
            frames.add(piece);
            while let Some(message) = frames.take().unwrap() {
                out.push(message);
            }
        }
        assert_eq!(out, messages);
    }
}

fn submission() -> Submission {
    Submission::new(1, NonZeroU64::new(1 << 40), vec![1, 2, 3, 4])
}

#[test]
fn what_a_program_says() {
    survives(&[
        Ask::Open("notepad.exe".into()),
        Ask::Allocate {
            usage: Use::Card,
            size: 1 << 33,
        },
        Ask::Submit(submission()),
        Ask::Free { resource: 3 },
    ]);
    survives(&[
        Answer::Opened {
            rings: 64,
            abilities: vec![9; 160],
        },
        Answer::Allocated {
            resource: 3,
            section: 0x1f4,
            offset: 65536,
        },
        Answer::Retired { ring: 1, fence: 2 },
    ]);
}

#[test]
fn what_the_pc_hears() {
    survives(&[
        ToPc::Hello { number: 9 },
        ToPc::Open {
            program: 1,
            name: "notepad.exe".into(),
        },
        ToPc::Section {
            section: 2,
            cookies: vec![[7; 16], [8; 16]],
        },
        ToPc::Allocate {
            program: 1,
            resource: 3,
            usage: Use::Commands,
            place: Place::new(2, 65536, 4096),
        },
        ToPc::Submit {
            program: 1,
            submission: submission(),
        },
        ToPc::Free {
            program: 1,
            resource: 3,
        },
        ToPc::Drop { section: 2 },
        ToPc::Close { program: 1 },
    ]);
    survives(&[
        FromPc::Hello { number: 0 },
        FromPc::Opened {
            program: 1,
            rings: 64,
            abilities: Vec::new(),
        },
        FromPc::Placed {
            section: 2,
            found: true,
        },
        FromPc::Freed {
            program: 1,
            resource: 3,
        },
        FromPc::Retired {
            program: 1,
            ring: 0,
            fence: 5,
        },
        FromPc::Lost { program: 1 },
    ]);
}

/// The driver's own structures, `vulkan/vn_renderer_losos.h`.
#[test]
fn the_layout_that_the_driver_has() {
    let allocated = Answer::Allocated {
        resource: 1,
        section: 2,
        offset: 3,
    };
    let numbers: Vec<u8> = [66_u32, 24, 1, 0, 2, 0, 3, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    assert_eq!(allocated.encode(), numbers);
}

#[test]
fn what_is_no_message_is_refused() {
    for bytes in [
        // No such kind, one of the other way, one too long, one too short.
        [99_u32, 0],
        [65, 0],
        [4, u32::MAX],
        [3, 0],
    ] {
        let mut frames = Frames::<Ask>::new(Limit::Program);
        for number in bytes {
            frames.add(&number.to_le_bytes());
        }
        frames.take().unwrap_err();
    }
}
