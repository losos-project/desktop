use std::io::Cursor;
use std::time::{Duration, Instant};

use app_windows_protocol::{WindowInfo, WindowKind};
use base64::Engine as _;

use super::*;
use crate::frames::memory::Memory;
use crate::stream::{self, Options};

/// A guest that sends what it is told to, read by the real thing.
struct Guest {
    messages: Vec<u8>,
    frames: Arc<Frames>,
    shared: Shared,
}

impl Guest {
    fn new(memory: Memory) -> Self {
        let mut frames = Frames::default();
        frames.memory = memory;
        let frames = Arc::new(frames);
        Guest {
            messages: Vec::new(),
            frames: frames.clone(),
            shared: Shared {
                link: Link::detached(),
                frames,
                stats: Stats::default(),
                sink: Arc::new(|_| ()),
            },
        }
    }

    fn send(&mut self, message: &Message) {
        self.messages.extend(message.encode());
    }

    fn open(&mut self, window: u32) {
        self.send(&Message::WindowOpened(WindowInfo {
            window,
            app: "app".into(),
            title: String::new(),
            x: 0.0,
            y: 0.0,
            width: 64.0,
            height: 64.0,
            scale: 1.0,
            kind: WindowKind::Normal,
            parent: None,
        }));
    }

    /// A keyframe of 64x64 black pixels.
    fn keyframe(window: u32) -> Video {
        let data = base64::prelude::BASE64_STANDARD
            .decode(
                "AAAAAWdCwAraEJsBEAAAAwAQAAADAyjxImoAAAABaM4PyAAAAWWIhDomKAAJAsnJyddddddddddddeA=",
            )
            .unwrap();
        Video {
            window,
            width: 64,
            height: 64,
            keyframe: true,
            micros: 0,
            data,
        }
    }

    /// Reads everything sent, as far as the guest hanging up.
    fn read(&mut self) {
        let shared = self.shared.clone();
        let options = Options {
            hardware: false,
            recording: None,
            every_picture: true,
        };
        stream::run(
            Cursor::new(std::mem::take(&mut self.messages)),
            shared.link,
            options,
            &shared.frames,
            shared.stats,
            &shared.sink,
        );
    }

    /// Waits until what is kept for pictures is as much as is said.
    fn settles_at(&self, bytes: usize) {
        let started = Instant::now();
        while self.frames.memory.taken() != bytes {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "{} bytes are kept, not {bytes}",
                self.frames.memory.taken()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn pictures(&self) -> u64 {
        let stats = self.shared.stats.lock().unwrap();
        stats.values().map(|s| s.pictures).sum()
    }
}

#[test]
fn a_window_that_stays_open_keeps_its_picture() {
    let mut guest = Guest::new(Memory::default());
    guest.open(1);
    guest.send(&Message::Video(Guest::keyframe(1)));
    guest.read();
    // One row more than the picture has, for the converter's vectors.
    guest.settles_at(64 * 4 * 65);
    assert_eq!(guest.frames.take(1).unwrap().width, 64);
    guest.settles_at(0);
}

#[test]
fn windows_that_closed_leave_nothing() {
    let mut guest = Guest::new(Memory::default());
    for window in 0..200 {
        guest.open(window);
        guest.send(&Message::Video(Guest::keyframe(window)));
        guest.send(&Message::Video(Guest::keyframe(window)));
        guest.send(&Message::WindowClosed(WindowRef { window }));
    }
    guest.read();
    guest.settles_at(0);
    assert!(guest.pictures() > 0);
}

#[test]
fn a_window_that_never_opened_is_not_decoded() {
    let mut guest = Guest::new(Memory::default());
    guest.send(&Message::Video(Guest::keyframe(1)));
    guest.read();
    guest.settles_at(0);
    assert_eq!(guest.pictures(), 0);
}

#[test]
fn threads_count_until_they_end() {
    let guest = Guest::new(Memory::default());
    let mut decoders = Decoders::new(false, false, guest.shared.clone());
    // Taking every turn keeps the threads at their first picture.
    let turns = decoders.turns.clone();
    let taken = (0..100)
        .take_while(|_| turns.0.try_send(()).is_ok())
        .count();
    for window in 0..100 {
        guest.frames.open(window);
        decoders.video(Guest::keyframe(window));
        decoders.close(window);
        guest.frames.close(window);
    }
    assert_eq!(decoders.running(), 64);
    (0..taken).for_each(|_| turns.1.recv().unwrap());
    guest.settles_at(0);
}

#[test]
fn a_guest_with_no_memory_left_gets_no_pictures() {
    // Room for the video, and for what FFmpeg keeps, but not the picture.
    let mut guest = Guest::new(Memory::of(16_000));
    guest.open(1);
    for _ in 0..3 {
        guest.send(&Message::Video(Guest::keyframe(1)));
    }
    guest.read();
    guest.settles_at(0);
    assert_eq!(guest.pictures(), 0);
    assert!(guest.frames.take(1).is_none());
}
