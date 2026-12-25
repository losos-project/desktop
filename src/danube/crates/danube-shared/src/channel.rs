//! The two bounded channels between the window and WebKit, and who wakes
//! whom when something is sent.

use crossbeam_channel::{Receiver, SendError, Sender, TrySendError};

use super::{Command, Event};
use crate::waker::Waker;

/// How many commands may wait for WebKit, and how many events for the
/// window. Each side drains the other's channel whole every time it
/// wakes, so neither fills unless the other has hung; a sender then
/// blocks rather than piling up work, except for frames, which are
/// dropped (the next one is as good).
const COMMANDS: usize = 64;
const EVENTS: usize = 256;

/// The window's end of the command channel, cloned into every thread that
/// asks WebKit for something: the window, derisk's menus, later `danube`
/// runs and the captive portal's recheck.
#[derive(Clone)]
pub struct Commands {
    tx: Sender<Command>,
    /// Makes WebKit's main loop drain the channel; safe from any thread.
    wake: fn(),
}

impl Commands {
    pub fn channel(wake: fn()) -> (Self, Receiver<Command>) {
        let (tx, rx) = crossbeam_channel::bounded(COMMANDS);
        (Self { tx, wake }, rx)
    }

    /// Sends `command` to WebKit and wakes its main loop to drain the
    /// channel. Once WebKit has stopped the command goes nowhere, which
    /// every sender is content with: it is stopping too.
    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
        (self.wake)();
    }
}

/// WebKit's end of the event channel, with the window's waker once the
/// window has attached it, so that each event also wakes the window.
pub struct Events {
    tx: Sender<Event>,
    waker: Option<Waker>,
    /// The command channel's sending end, for a signal handler that has
    /// to put a command of its own behind the one being handled.
    commands: Commands,
}

impl Events {
    #[must_use]
    pub fn channel(commands: Commands) -> (Self, Receiver<Event>) {
        let (tx, rx) = crossbeam_channel::bounded(EVENTS);
        (
            Self {
                tx,
                waker: None,
                commands,
            },
            rx,
        )
    }

    pub fn attach(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// The command channel, for a thread of WebKit's that reports back.
    #[must_use]
    pub fn commands(&self) -> Commands {
        self.commands.clone()
    }

    /// Queues `command` for WebKit's own thread to handle next.
    pub fn defer(&self, command: Command) {
        self.commands.send(command);
    }

    /// Queues `event` for the window and wakes it, waiting while the channel
    /// is full; a frame is dropped instead.
    ///
    /// # Errors
    /// Gives `event` back when the window has stopped.
    pub fn send(&self, event: Event) -> Result<(), SendError<Event>> {
        let sent = match event {
            // A frame the window has not drawn yet is replaced by the
            // next, never queued behind it.
            Event::Frame(..) | Event::PopupFrame(..) => match self.tx.try_send(event) {
                Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
                Err(TrySendError::Disconnected(event)) => Err(SendError(event)),
            },
            event => self.tx.send(event),
        };
        if let Some(waker) = &self.waker {
            waker.wake();
        }
        sent
    }
}
