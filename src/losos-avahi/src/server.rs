//! Avahi's name on the system bus, and who answers there.

use std::{
    io,
    thread::{self, JoinHandle},
};

use zbus::{
    MatchRule, Message,
    blocking::{Connection, MessageIterator, connection::Builder, fdo::DBusProxy},
    message::{Header, Type},
    zvariant::ObjectPath,
};

use crate::{
    answers::Answers, call::Call, clients::Clients, error::Refusal, resolved::Resolved, wait::Wait,
};

pub struct Server {
    bus: Connection,
    resolved: Resolved,
    clients: Clients,
}

impl Server {
    pub fn connect() -> zbus::Result<Self> {
        let bus = Connection::system()?;
        // Resolved takes longer than a program waits when nobody answers, so
        // its answers come over a connection of their own.
        let resolved = Resolved::on(&Builder::system()?.build()?)?;
        Ok(Self {
            bus,
            resolved,
            clients: Clients::default(),
        })
    }

    /// Answers for as long as the bus is there.
    pub fn run(mut self) -> zbus::Result<()> {
        let messages = MessageIterator::from(&self.bus);
        let left = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(2, "")?
            .build();
        DBusProxy::new(&self.bus)?.add_match_rule(left)?;
        self.bus.request_name("org.freedesktop.Avahi")?;
        for message in messages {
            let message = message?;
            if let Err(error) = self.handle(&message) {
                tracing::debug!(%error, "no answer");
            }
        }
        Ok(())
    }

    fn handle(&mut self, message: &Message) -> zbus::Result<()> {
        let header = message.header();
        let sender = header.sender().map(ToString::to_string);
        let sender = sender.unwrap_or_default();
        match Call::read(message) {
            Some(call) => match call.and_then(|call| self.answer(message, &sender, call)) {
                Ok(answer) => answer,
                Err(refusal) => self.bus.reply_error(&header, refusal, &refusal.to_string()),
            },
            None if sender == "org.freedesktop.DBus" => {
                let (name, ..): (String, String, String) = message.body().deserialize()?;
                self.clients.forget(&name);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Answers `call`, or has a thread look for what it asks.
    fn answer(
        &mut self,
        message: &Message,
        sender: &str,
        call: Call,
    ) -> Result<zbus::Result<()>, Refusal> {
        let header = &message.header();
        let path = header.path().map_or("", ObjectPath::as_str);
        Ok(match call {
            Call::Ping => self.bus.reply(header, &()),
            Call::Version => self.bus.reply(header, &"avahi 0.8"),
            Call::ApiVersion => self.bus.reply(header, &0x0204_u32),
            // Running.
            Call::State => self.bus.reply(header, &2_i32),
            Call::Start if self.clients.has(sender, path) => self.bus.reply(header, &()),
            Call::Start => return Err(Refusal::Object),
            Call::Free => {
                self.clients.free(sender, path)?;
                self.bus.reply(header, &())
            }
            Call::Browse(kind, reach) => {
                self.open(header, sender, "ServiceBrowser", move |answers, wait| {
                    answers.browse(&kind, reach, wait)
                })?
            }
            Call::Records(name, number, reach) => {
                self.open(header, sender, "RecordBrowser", move |answers, _| {
                    answers.records(&name, number, reach)
                })?
            }
            Call::Resolver(sought) => {
                self.open(header, sender, "ServiceResolver", move |answers, _| {
                    answers.place(&sought)
                })?
            }
            Call::Resolve(sought) => {
                let (bus, resolved) = (self.bus.clone(), self.resolved.clone());
                let call = message.clone();
                Self::aside(move || match resolved.place(&sought) {
                    Ok(answer) => bus.reply(&call.header(), &answer),
                    Err(refusal) => bus.reply_error(&call.header(), refusal, &refusal.to_string()),
                })?;
                Ok(())
            }
        })
    }

    /// Says where the object for a question is, and then looks for answers.
    fn open<Look>(
        &mut self,
        header: &Header<'_>,
        client: &str,
        what: &str,
        look: Look,
    ) -> Result<zbus::Result<()>, Refusal>
    where
        Look: FnOnce(&Answers, &Wait) -> zbus::Result<()> + Send + 'static,
    {
        let (path, wait) = self.clients.open(client, what)?;
        let answers = Answers::of(&self.resolved, &self.bus, client, &path);
        let replied = ObjectPath::try_from(path)
            .map_err(Into::into)
            .and_then(|path| self.bus.reply(header, &path));
        Self::aside(move || look(&answers, &wait))?;
        Ok(replied)
    }

    /// Does `work` in a thread of its own, if there can be one more.
    fn aside<Work>(work: Work) -> Result<JoinHandle<()>, Refusal>
    where
        Work: FnOnce() -> zbus::Result<()> + Send + 'static,
    {
        let logged = move || {
            if let Err(error) = work() {
                tracing::debug!(%error, "answers ended");
            }
        };
        let thread: io::Result<_> = thread::Builder::new().spawn(logged);
        thread.map_err(|_| Refusal::TooMany)
    }
}
