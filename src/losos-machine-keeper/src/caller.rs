//! Who asks, and whether they may: polkit knows, and asks for a password
//! where its rules want one (nixos/pkgs/losos-machine-keeper).

use std::collections::HashMap;

use zbus::{Connection, message::Header, zvariant::Value};

use crate::{Error, Result, Wants, host::Tool};

/// Whoever called.
pub struct Caller<'a> {
    bus: &'a Connection,
    name: String,
    user: u32,
    /// Whether they let polkit ask for a password.
    asks: bool,
}

/// What polkit is asked about.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Making, starting, stopping and removing machines.
    Manage,
    /// Giving one something of the computer's.
    GiveHost,
}

impl Action {
    fn id(self) -> &'static str {
        match self {
            Action::Manage => "org.losos.machines.manage",
            Action::GiveHost => "org.losos.machines.give-host",
        }
    }
}

impl<'a> Caller<'a> {
    /// Whoever sent the message with this header.
    ///
    /// # Errors
    /// They have left the bus.
    pub async fn of(bus: &'a Connection, header: &Header<'_>) -> Result<Caller<'a>> {
        let gone = |error: &dyn std::fmt::Display| Error::Refused(error.to_string());
        let sender = header.sender().ok_or_else(|| gone(&"nobody asks"))?;
        let bus_itself = zbus::fdo::DBusProxy::new(bus)
            .await
            .map_err(|error| gone(&error))?;
        let user = bus_itself
            .get_connection_unix_user(sender.clone().into())
            .await
            .map_err(|error| gone(&error))?;
        let flags = header.primary().flags();
        Ok(Caller {
            bus,
            name: sender.to_string(),
            user,
            asks: flags.contains(zbus::message::Flags::AllowInteractiveAuth),
        })
    }

    /// Their number.
    #[must_use]
    pub fn user(&self) -> u32 {
        self.user
    }

    /// Their name.
    ///
    /// # Errors
    /// They have none.
    pub fn person(&self) -> Result<String> {
        Tool::run("id", &["-nu", &self.user.to_string()])
    }

    /// Whether they may manage machines.
    ///
    /// # Errors
    /// They may not.
    pub async fn may_manage(&self) -> Result<()> {
        self.may(Action::Manage, "", &[]).await
    }

    /// Whether they may give the machine `name` all it wants beyond what it
    /// had `before`. What is the OS's own to say, only root may.
    ///
    /// # Errors
    /// They may not.
    pub async fn may_give(&self, name: &str, wants: &Wants, before: &Wants) -> Result<()> {
        if self.user == 0 {
            return Ok(());
        }
        if let Some(reserved) = wants.reserved().union(before.reserved()).next() {
            return Err(Error::Refused(format!(
                "only LosOS itself gives a machine {reserved}"
            )));
        }
        let new = wants.beyond(before);
        if new.is_empty() {
            return Ok(());
        }
        self.may(Action::GiveHost, name, &new).await
    }

    async fn may(&self, action: Action, machine: &str, given: &[&str]) -> Result<()> {
        if self.user == 0 {
            return Ok(());
        }
        let subject = (
            "system-bus-name",
            HashMap::from([("name", Value::from(self.name.as_str()))]),
        );
        // A definition's own text: nothing in it breaks up what is asked.
        let given = given.join(", ").replace(char::is_control, " ");
        let mut details = HashMap::new();
        if action == Action::GiveHost {
            details.insert("machine", machine);
            details.insert("given", given.as_str());
            details.insert(
                "polkit.message",
                "Authentication is required to give the machine $(machine) $(given)",
            );
        }
        let answer = self
            .bus
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "CheckAuthorization",
                &(subject, action.id(), details, u32::from(self.asks), ""),
            )
            .await
            .map_err(|error| Error::Refused(format!("polkit does not answer: {error}")))?;
        let body = answer.body();
        let (allowed, _, _): (bool, bool, HashMap<String, String>) = body
            .deserialize()
            .map_err(|error| Error::Refused(format!("polkit's answer: {error}")))?;
        if allowed {
            Ok(())
        } else {
            Err(Error::Refused(match action {
                Action::Manage => "you may not manage machines".to_owned(),
                Action::GiveHost => format!("you may not give a machine {given}"),
            }))
        }
    }
}
