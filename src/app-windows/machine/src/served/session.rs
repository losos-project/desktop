//! One connection from the PC.

use std::{
    io,
    marker::PhantomData,
    net::Shutdown,
    os::unix::process::CommandExt as _,
    process::{Child, Command, Stdio},
    thread,
};

use app_server_core::files::Incoming;
use app_windows_files::Server;
use app_windows_protocol::{self as protocol, ErrorMessage, Launch, Message};
use vsock::{VMADDR_CID_HOST, VsockAddr, VsockStream};

use super::{Guest, Waypipe};

/// A connection.
pub(super) struct Session<G> {
    stream: VsockStream,
    peer: VsockAddr,
    incoming: Option<Incoming>,
    guest: PhantomData<G>,
}

/// What the PC is told, and whether that is the last of it.
enum Answer {
    Say(Message),
    Fail(String),
    Nothing,
    HangUp,
}

impl<G: Guest> Session<G> {
    pub(super) fn new(stream: VsockStream, peer: VsockAddr) -> Self {
        Self {
            stream,
            peer,
            incoming: G::packages().map(|(folder, opener)| Incoming::new(folder, opener)),
            guest: PhantomData,
        }
    }

    /// Answers until the PC hangs up, or until the app it had started is over.
    pub(super) fn serve(mut self) {
        // Programs in here have no business with it.
        if self.peer.cid() != VMADDR_CID_HOST {
            return;
        }
        while let Ok(message) = protocol::read(&mut self.stream) {
            // A PC that hung up is noticed at the next read.
            let _ = match self.answer(message) {
                Answer::Say(message) => protocol::write(&mut self.stream, &message),
                Answer::Fail(message) => {
                    eprintln!("{message}");
                    let said = Message::Error(ErrorMessage { message });
                    let _ = protocol::write(&mut self.stream, &said);
                    return;
                }
                Answer::Nothing => Ok(()),
                Answer::HangUp => return,
            };
        }
    }

    fn answer(&mut self, message: Message) -> Answer {
        match message {
            Message::ListApps => Answer::Say(Message::Apps(G::apps())),
            Message::Launch(launch) => match self.run(&launch) {
                Ok(()) => Answer::HangUp,
                Err(why) => Answer::Fail(why),
            },
            Message::FileStart(_) | Message::FileData(_) | Message::FileEnd(_) => {
                self.receive(&message).unwrap_or_else(Answer::Fail)
            }
            // Only the end of the connection ends it.
            Message::Files => match Server::serve(&self.stream, &self.stream) {
                Ok(()) => Answer::HangUp,
                Err(why) => Answer::Fail(format!("files: {why}")),
            },
            other => {
                eprintln!("ignoring {other:?}");
                Answer::Nothing
            }
        }
    }

    /// Takes a piece of a package, and installs it after the last one.
    fn receive(&mut self, message: &Message) -> Result<Answer, String> {
        let refused = || format!("{} takes no packages", G::name());
        let incoming = self.incoming.as_mut().ok_or_else(refused)?;
        match message {
            Message::FileStart(start) => incoming.start(start)?,
            Message::FileData(data) => incoming.data(data)?,
            Message::FileEnd(end) => {
                let (saved, failed) = incoming.end(end.file)?;
                return match failed {
                    None => Ok(Answer::Say(Message::FileSaved(saved))),
                    Some(why) => Err(why),
                };
            }
            _ => {}
        }
        Ok(Answer::Nothing)
    }

    /// Runs an app until it ends, or the PC hangs up, which ends it: with its
    /// windows gone, nobody could.
    fn run(&mut self, launch: &Launch) -> Result<(), String> {
        let mut app = Self::start(launch)?;
        let group = app.id();
        let line = self.stream.try_clone().map_err(|why| why.to_string())?;
        let ended = thread::spawn(move || {
            // How it ends is the app's business.
            let _ = app.wait();
            let _ = line.shutdown(Shutdown::Both);
        });
        // The PC says nothing more, so this is over when the line is.
        let _ = io::copy(&mut self.stream, &mut io::sink());
        if !ended.is_finished() {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", "--", &format!("-{group}")])
                .status();
        }
        let _ = ended.join();
        Ok(())
    }

    /// The app under waypipe, both in a process group of their own.
    fn start(launch: &Launch) -> Result<Child, String> {
        let port = launch.windows().ok_or("no port to show windows at")?;
        G::app(launch.id(), launch.file(), &Waypipe::to(port))?
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|why| format!("{} could not start {}: {why}", G::name(), launch.id()))
    }
}
