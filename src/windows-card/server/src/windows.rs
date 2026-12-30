//! The server's threads around [`Card`], which waits for nothing itself.

use std::io;
use std::mem;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use windows_card_protocol::{Answer, Ask, Cookie, Frames, FromPc, Limit, Message, Name, ToPc};
use windows_card_server::{Card, Machine};
use windows_card_system::{Pipe, Privilege, Program, Random, Section, Stream};

/// Windows' own calls.
pub struct Windows;

impl Machine for Windows {
    type Section = Section;
    type Program = Program;

    fn section(&self, size: u64) -> io::Result<Section> {
        Section::new(size)
    }

    fn mark(&self, section: &Section, cookies: &[Cookie]) -> io::Result<()> {
        section.mark(cookies)
    }

    fn share(&self, section: &Section, program: &Program) -> io::Result<u64> {
        section.share(program)
    }

    fn left(&self) -> io::Result<u64> {
        Section::left()
    }

    fn random(&self) -> io::Result<Cookie> {
        Random::bytes()
    }
}

/// What all threads share.
type Shared = Arc<Mutex<Card<Windows>>>;

impl Windows {
    /// Serves programs and the PC for as long as Windows runs.
    pub fn serve() -> io::Result<()> {
        Privilege::LockMemory.take()?;
        let first = Pipe::new(Name::Pipe.text(), true)?;
        let card: Shared = Arc::new(Mutex::new(Card::new(Self)));
        let programs = card.clone();
        thread::Builder::new()
            .name("programs".into())
            .spawn(move || Self::let_in(first, &programs))?;
        loop {
            // The port is there once its driver is, and has nothing to say
            // while nobody on the PC listens.
            let _ = Self::listen(&card);
            Self::lock(&card).disconnected();
            thread::sleep(Duration::from_secs(1));
        }
    }

    fn lock(card: &Shared) -> MutexGuard<'_, Card<Self>> {
        card.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hears what the PC says until it says nothing more.
    fn listen(card: &Shared) -> io::Result<()> {
        let port = Arc::new(Stream::port(Name::Port.text())?);
        let (pc, messages) = mpsc::channel::<ToPc>();
        let (reading, read) = mpsc::channel::<()>();
        let out = port.clone();
        let writer = thread::Builder::new()
            .name("to the PC".into())
            .spawn(move || {
                Self::write(&out, &messages);
                // A write fails while nobody on the PC listens. A read just
                // waits then, and may begin only after it was cancelled once.
                let pause = Duration::from_millis(50);
                while read.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
                    out.cancel();
                }
            })?;
        Self::lock(card).connected(pc);
        let heard = Self::read(&port, Limit::Pc, |message: FromPc| {
            Self::lock(card).hear(message);
        });
        drop(reading);
        Self::lock(card).disconnected();
        port.cancel();
        let _ = writer.join();
        heard
    }

    /// Passes on every message that arrives, until the other end is gone.
    fn read<T: Message>(stream: &Stream, limit: Limit, mut take: impl FnMut(T)) -> io::Result<()> {
        let mut frames = Frames::new(limit);
        let mut bytes = vec![0; 1 << 16];
        loop {
            let size = stream.read(&mut bytes)?;
            if size == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            frames.add(&bytes[..size]);
            while let Some(message) = frames.take()? {
                take(message);
            }
        }
    }

    /// Writes messages until nobody has more, those that wait at once.
    fn write<T: Message>(stream: &Stream, messages: &Receiver<T>) {
        while let Ok(first) = messages.recv() {
            let bytes: Vec<u8> = std::iter::once(first)
                .chain(messages.try_iter())
                .flat_map(|message| message.encode())
                .collect();
            if stream.write_all(&bytes).is_err() {
                stream.cancel();
                return;
            }
        }
    }

    /// Takes in every program that comes. The next end of the pipe is there
    /// before the last one goes, or a program in between would find none.
    fn let_in(mut pipe: Pipe, card: &Shared) {
        loop {
            let came = pipe.wait();
            let next = loop {
                match Pipe::new(Name::Pipe.text(), false) {
                    Ok(next) => break next,
                    Err(_) => thread::sleep(Duration::from_secs(1)),
                }
            };
            let this = mem::replace(&mut pipe, next);
            if came.is_ok() {
                let card = card.clone();
                // Without a thread the pipe closes, and the program draws
                // without the card.
                let _ = thread::Builder::new()
                    .name("program".into())
                    .spawn(move || Self::program(this, &card));
            }
        }
    }

    fn program(pipe: Pipe, card: &Shared) -> io::Result<()> {
        let program = pipe.program()?;
        let pipe = Arc::new(pipe);
        let (sender, answers) = mpsc::channel::<Answer>();
        let out = pipe.clone();
        let writer = thread::Builder::new()
            .name("to a program".into())
            .spawn(move || {
                Self::write(out.stream(), &answers);
                out.close();
            })?;
        let number = Self::lock(card).come(program, sender);
        let ended = Self::read(pipe.stream(), Limit::Program, |ask: Ask| {
            Self::lock(card).ask(number, ask);
        });
        Self::lock(card).gone(number);
        pipe.close();
        let _ = writer.join();
        ended
    }
}
