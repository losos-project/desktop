//! An app's call for its secret, answered inside the machine.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Result, Write};
use std::os::fd::OwnedFd;

use zbus::message::{Header, Type};
use zbus::names::UniqueName;
use zbus::zvariant::{ObjectPath, Value};

use crate::answer::{Answer, Portal, Reply};
use crate::message::Message;
use crate::session::Session;

/// A call of `RetrieveSecret`. The host asks the portal and hands over the
/// secret, and the app sees what the portal would have sent it: the path of
/// a request, the secret in the file it opened, and the request's end.
pub struct Retrieval<'a, D> {
    pub session: &'a Session<'a, D>,
    pub message: &'a Message,
    pub header: Header<'a>,
}

impl Retrieval<'_, ()> {
    /// Whether `header` is of such a call.
    pub fn is(header: &Header<'_>) -> bool {
        header.message_type() == Type::MethodCall
            && header
                .interface()
                .is_some_and(|i| i == Portal::Secret.text())
            && header
                .member()
                .is_some_and(|m| m == Portal::RetrieveSecret.text())
    }
}

impl<D: Fn() -> Result<S> + Sync, S: Read> Retrieval<'_, D> {
    pub fn run(&self, mut files: Vec<OwnedFd>) -> zbus::Result<()> {
        // Read by hand: a file's place in the list is a number like any.
        let body = self.message.body();
        let options = body.deserialize::<(u32, HashMap<&str, Value>)>();
        let (Ok(((0, options), _)), Some(file), true) = (options, files.pop(), files.is_empty())
        else {
            return self.session.refuse(
                &self.header,
                "org.freedesktop.DBus.Error.InvalidArgs",
                "RetrieveSecret takes one open file and options",
            );
        };
        let answer = (self.session.dial)().map(BufReader::new);
        let asked = answer.and_then(|mut answer| Ok((Answer::line(&mut answer)?, answer)));
        let Ok((portal, answer)) = asked else {
            return self.session.refuse(
                &self.header,
                "org.freedesktop.portal.Error.Failed",
                "the host has no secret for the app",
            );
        };
        let request = self.request(&options)?;
        self.took(&portal, &request)?;
        let mut answer = Answer::read(answer).unwrap_or_else(|_| Answer::none());
        if File::from(file).write_all(&answer.secret).is_err() {
            answer.reply = Reply::Failed.number();
        }
        self.ended(&portal, &request, answer.reply)
    }

    /// The path the app expects its request at, which the portal makes from
    /// the app's name on the bus and the token in the call.
    fn request(&self, options: &HashMap<&str, Value>) -> zbus::Result<ObjectPath<'static>> {
        let name = self.session.name.get().map_or("", |name| name.as_str());
        let sender = name.trim_start_matches(':').replace('.', "_");
        let token = options
            .get("handle_token")
            .and_then(|token| token.downcast_ref().ok());
        let token = token.map_or_else(
            || format!("losos{}", self.header.primary().serial_num()),
            |token: &str| token.to_owned(),
        );
        let path = format!("{}/request/{sender}/{token}", Portal::Path.text());
        Ok(ObjectPath::try_from(path)?)
    }

    fn took(&self, portal: &str, request: &ObjectPath<'_>) -> zbus::Result<()> {
        let mut answer =
            zbus::Message::method_return(&self.header)?.sender(UniqueName::try_from(portal)?)?;
        if let Some(app) = self.session.name.get() {
            answer = answer.destination(app)?;
        }
        Ok(self.session.write(answer.build(request)?.data())?)
    }

    fn ended(&self, portal: &str, request: &ObjectPath<'_>, reply: u32) -> zbus::Result<()> {
        let interface = Portal::Request.text();
        let mut end = zbus::Message::signal(request, interface, Portal::Response.text())?
            .sender(UniqueName::try_from(portal)?)?;
        if let Some(app) = self.session.name.get() {
            end = end.destination(app)?;
        }
        let end = end.build(&(reply, HashMap::<&str, Value>::new()))?;
        Ok(self.session.write(end.data())?)
    }
}
