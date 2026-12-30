//! "Open" on a package in Files: the portal, asked as an app would.

use std::{collections::HashMap, fs::File, os::fd::AsFd as _, path::Path};

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{Fd, OwnedObjectPath, OwnedValue, Value},
};

use crate::portal::Portal;

/// A request for one file.
#[derive(Debug)]
pub struct Client(Connection);

impl Client {
    pub fn new() -> zbus::Result<Self> {
        Portal::connect().map(Self)
    }

    /// Asks for `package` to be opened, and waits until it is. The portal
    /// tells the person what went wrong; the word for it is the error.
    pub fn open(&self, package: &Path) -> Result<(), String> {
        let file = File::open(package).map_err(|e| e.to_string())?;
        let (response, results) = self.ask(&file).map_err(|e| e.to_string())?;
        if response == 0 {
            return Ok(());
        }
        let reason = results
            .get("reason")
            .and_then(|why| <&str>::try_from(why).ok());
        Err(reason.unwrap_or("failed").to_owned())
    }

    fn ask(&self, file: &File) -> zbus::Result<(u32, HashMap<String, OwnedValue>)> {
        let token = "open";
        let me = self.0.unique_name().map_or("", |name| name.as_str());
        let path = Portal::request_path(me, token);
        // Before asking, or the answer could come first.
        let request = Proxy::new(
            &self.0,
            Portal::name(),
            path,
            "org.freedesktop.portal.Request",
        )?;
        let mut answers = request.receive_signal("Response")?;
        let options = HashMap::from([("handle_token", Value::from(token))]);
        let portal = Proxy::new(&self.0, Portal::name(), Portal::path(), Portal::name())?;
        let ask = ("", Fd::from(file.as_fd()), options);
        let _: OwnedObjectPath = portal.call("OpenFile", &ask)?;
        let answer = answers.next().ok_or(zbus::Error::InvalidReply)?;
        answer.body().deserialize()
    }
}
