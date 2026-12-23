//! The machine's half: runs the command and joins it to the host.

use std::fs::File;
use std::io::{self, Read, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use losos_vm_call::exit_code;

use crate::{Job, Launch, Link, Size, Started, Tag, Token};

/// The machine's end of one run.
pub struct Runner<L: Link> {
    link: L,
    /// What the threads that send share, so no frame lands in another.
    sender: Mutex<L>,
}

impl<L: Link> Runner<L> {
    /// Takes the connection and says who is calling.
    ///
    /// # Errors
    /// The connection.
    pub fn new(mut link: L, token: &Token) -> io::Result<Runner<L>> {
        Tag::Hello.send(&mut link, token.text().as_bytes())?;
        let sender = Mutex::new(link.twin()?);
        Ok(Runner { link, sender })
    }

    /// Runs the command the host asks for, to its end.
    ///
    /// # Errors
    /// The host asks for nothing sensible, or the command does not start.
    pub fn run(mut self, token: Token, launch: &impl Launch) -> io::Result<()> {
        let job = Job::receive(token, &mut self.link)?;
        let command = launch.command(&job);
        let started = if job.terminal.is_some() {
            Started::on_terminal(command, job.size)
        } else {
            Started::on_pipes(command)
        };
        let mut started = started.inspect_err(|error| {
            self.send(Tag::Errors, format!("flatpak: {error}\n").as_bytes());
            self.send(Tag::Exit, &1i32.to_be_bytes());
        })?;
        let mut from_host = self.link.twin()?;
        let ended = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let (input, terminal) = (started.input.take(), started.terminal.take());
            let (this, job, ended) = (&self, &job, &ended);
            scope.spawn(move || Self::take_input(&mut from_host, input, terminal.as_ref()));
            // The host hangs up once it has the status, or when it is
            // interrupted. The command may not have started by then.
            scope.spawn(move || {
                this.link.wait_for_hang_up();
                while !ended.load(Ordering::Acquire) {
                    launch.stop(job);
                    std::thread::sleep(Duration::from_millis(200));
                }
            });
            let outputs: Vec<_> = started
                .outputs
                .drain(..)
                .map(|(tag, output)| scope.spawn(move || this.pass_on(tag, output)))
                .collect();
            for output in outputs {
                let _ = output.join();
            }
            let status = started.child.wait().map_or(1, exit_code);
            ended.store(true, Ordering::Release);
            self.send(Tag::Exit, &status.to_be_bytes());
        });
        Ok(())
    }

    fn send(&self, tag: Tag, payload: &[u8]) -> bool {
        self.sender
            .lock()
            .is_ok_and(|mut link| tag.send(&mut *link, payload).is_ok())
    }

    /// Sends what the command prints until it has closed `output`. A
    /// terminal says so with an error, once nobody has its other end.
    fn pass_on(&self, tag: Tag, mut output: File) {
        let mut piece = vec![0u8; 64 * 1024];
        while let Ok(read) = output.read(&mut piece) {
            if read == 0 || !self.send(tag, &piece[..read]) {
                break;
            }
        }
    }

    /// Hands the host's input to the command until the host hangs up.
    fn take_input(link: &mut L, mut input: Option<File>, terminal: Option<&File>) {
        while let Ok(Some((tag, payload))) = Tag::receive(link) {
            match (tag, &mut input, &terminal) {
                (Tag::Input, Some(input), _) => {
                    // A command that has stopped reading runs on.
                    let _ = input.write_all(&payload);
                }
                (Tag::InputEnd, _, _) => input = None,
                (Tag::Size, _, Some(terminal)) => {
                    if let Some(size) = Size::decode(&payload) {
                        let _ = Started::resize(terminal, size);
                    }
                }
                _ => {}
            }
        }
    }
}
