//! The host's half once the machine has called: this terminal's input goes
//! there, and what `flatpak` prints comes back.

use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};

use losos_vm_call::encode_args;
use miette::{IntoDiagnostic, WrapErr, bail, miette};
use signal_hook::{consts::SIGWINCH, iterator::Signals};

use crate::{Files, Link, RawMode, Tag, Terminal};

/// The host's end of one run.
pub struct Host<L: Link> {
    link: L,
    /// What the threads that send share, so no frame lands in another.
    sender: Arc<Mutex<L>>,
}

impl<L: Link> Host<L> {
    /// Takes the connection.
    ///
    /// # Errors
    /// No file descriptor to be had.
    pub fn new(link: L) -> io::Result<Host<L>> {
        let sender = Arc::new(Mutex::new(link.twin()?));
        Ok(Host { link, sender })
    }

    /// Runs `flatpak` there as `files` has it, and returns its status.
    ///
    /// # Errors
    /// A file cannot be read, or the machine goes away in between.
    pub fn run(mut self, files: &Files, terminal: Option<&Terminal>) -> miette::Result<u8> {
        files
            .send(&mut self.link)
            .into_diagnostic()
            .wrap_err("cannot copy the file to the Flatpak machine")?;
        self.start(files, terminal).into_diagnostic()?;
        let _raw = terminal
            .map(|_| RawMode::enter())
            .transpose()
            .into_diagnostic()?;
        self.forward_input(terminal.is_some() || Self::reads(&files.args));
        self.follow()
    }

    /// Whether `args` run something that reads its input. Any other command
    /// only does on a terminal, and taking input it never asked for would
    /// eat the rest of a script's.
    #[must_use]
    pub fn reads(args: &[String]) -> bool {
        args.iter()
            .find(|arg| !arg.starts_with('-'))
            .is_some_and(|command| ["run", "enter"].contains(&command.as_str()))
    }

    fn start(&mut self, files: &Files, terminal: Option<&Terminal>) -> io::Result<()> {
        if let Some(terminal) = terminal {
            Tag::Terminal.send(&mut self.link, terminal.kind.as_bytes())?;
            // Heard from here on, so no change is missed after this size.
            let mut changes = Signals::new([SIGWINCH])?;
            Self::send_size(&self.sender);
            let sender = Arc::clone(&self.sender);
            std::thread::spawn(move || {
                for _ in changes.forever() {
                    Self::send_size(&sender);
                }
            });
        }
        Tag::Args.send(&mut self.link, &encode_args(&files.args))
    }

    fn send_size(sender: &Mutex<L>) {
        if let (Some(size), Ok(mut link)) = (Terminal::size(), sender.lock()) {
            let _ = Tag::Size.send(&mut *link, &size.encode());
        }
    }

    /// Sends this program's input on, in a thread that lasts as long as the
    /// program: it is waiting for a key when the command ends.
    fn forward_input(&self, wanted: bool) {
        let sender = Arc::clone(&self.sender);
        std::thread::spawn(move || {
            let mut piece = vec![0u8; 64 * 1024];
            let mut input = io::stdin().lock();
            loop {
                let read = if wanted {
                    input.read(&mut piece).unwrap_or(0)
                } else {
                    0
                };
                let Ok(mut link) = sender.lock() else { return };
                if read == 0 {
                    let _ = Tag::InputEnd.send(&mut *link, &[]);
                    return;
                }
                if Tag::Input.send(&mut *link, &piece[..read]).is_err() {
                    return;
                }
            }
        });
    }

    /// Prints what comes back until the command has exited.
    fn follow(&mut self) -> miette::Result<u8> {
        let (mut output, mut errors) = (io::stdout(), io::stderr());
        loop {
            let Some((tag, payload)) = Tag::receive(&mut self.link).unwrap_or(None) else {
                bail!("the Flatpak machine stopped before flatpak had finished");
            };
            match tag {
                Tag::Output => {
                    let printed = output.write_all(&payload).and_then(|()| output.flush());
                    // Nobody reads on (`flatpak list | head`): the command
                    // ends as it would here, with a shell's SIGPIPE status.
                    if printed.is_err() {
                        self.link.hang_up();
                        return Ok(141);
                    }
                }
                Tag::Errors => {
                    let _ = errors.write_all(&payload);
                }
                Tag::Exit => {
                    let status = <[u8; 4]>::try_from(payload.as_slice())
                        .map_err(|_| miette!("the Flatpak machine sent no status"))?;
                    return Ok(u8::try_from(i32::from_be_bytes(status)).unwrap_or(1));
                }
                _ => return Err(miette!("the Flatpak machine sent something unexpected")),
            }
        }
    }
}
