//! The portal machine follows who signs in and out, as logind says it, so
//! that it has booted long before the first dialog.

use std::process::Command;
use std::sync::atomic::Ordering;

use tracing::{info, warn};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::{Message, Type};
use zbus::MatchRule;

use super::caller::active_person;
use super::portal::systemctl;
use super::Relay;
use crate::Person;

impl Relay {
    /// Starts the machine, and keeps it with the person in front for as long
    /// as the system bus is there.
    pub(super) fn follow(&self) {
        if let Err(e) = self.keep_following() {
            warn!(error = %e, "cannot tell who signs in");
        }
    }

    fn keep_following(&self) -> zbus::Result<()> {
        let bus = Connection::system()?;
        let logind = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.login1")?
            .path_namespace("/org/freedesktop/login1")?
            .build();
        // Listening first, so nobody signs in unseen while it starts.
        let signals = MessageIterator::for_match_rule(logind, &bus, None)?;
        self.keep_up();
        for signal in signals {
            if Self::matters(&signal?) {
                self.keep_up();
            }
        }
        Ok(())
    }

    /// Whether another session may be in front after `signal`, or one ended.
    pub(super) fn matters(signal: &Message) -> bool {
        let header = signal.header();
        let member = header.member().map_or("", |member| member.as_str());
        match member {
            "SessionRemoved" | "UserRemoved" => true,
            "PropertiesChanged" => header
                .path()
                .is_some_and(|path| path.as_str() == "/org/freedesktop/login1/seat/seat0"),
            _ => false,
        }
    }

    /// Hands the machine to the person in front, and takes it back from one
    /// who has signed out: homed can't close a home something has open.
    fn keep_up(&self) {
        let _one = self.starting.lock().unwrap();
        let whose = self.whose();
        let left = whose.as_deref().is_some_and(|line| !Self::signed_in(line));
        if left {
            info!("its person has signed out; starting the portal machine afresh");
        }
        if left || !self.runs() {
            // One that ended by itself has left its person's name and sockets.
            self.end();
            // Where that is not for KVM to run, the first request starts it
            // (modules/portal-machine.nix).
            systemctl(&["start", "losos-portal-early.service"]);
        }
        if !self.runs() {
            return;
        }
        // Who has no home, as the login screen, needs no dialogs.
        let theirs =
            |person: &Person| Self::shares(person).is_ok() && Self::signed_in(&person.name);
        let Some(person) = active_person().filter(theirs) else {
            return;
        };
        let someones = whose.is_some() && !left;
        if someones && self.busy.load(Ordering::SeqCst) > 0 {
            return;
        }
        if let Err(e) = self.run_for(&person) {
            warn!(person = %person.name, error = %e, "the portal machine is not theirs yet");
        }
    }

    /// Whether the person of `line`, which their name begins, has a session
    /// that is not closing.
    fn signed_in(line: &str) -> bool {
        let name = line.split(':').next().unwrap_or_default();
        Command::new("loginctl")
            .args(["show-user", name, "-p", "State", "--value"])
            .output()
            .is_ok_and(|said| {
                matches!(said.stdout.trim_ascii(), b"opening" | b"active" | b"online")
            })
    }
}
