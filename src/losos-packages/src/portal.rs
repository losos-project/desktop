//! The portal on the session bus (docs/packages.md).

use std::{
    collections::HashMap,
    fs::File,
    os::fd::OwnedFd,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

use tracing::warn;
use zbus::{
    blocking::{Connection, connection::Builder, fdo::DBusProxy},
    fdo,
    message::Header,
    names::OwnedUniqueName,
    zvariant::{self, OwnedObjectPath, OwnedValue, Value},
};

use losos_package_kinds::System;

use crate::{
    desk::{Desk, Wish},
    origin::Origin,
    problem::Problem,
    request::Request,
};

/// The object that takes requests.
#[derive(Debug)]
pub struct Portal {
    desk: Arc<Desk>,
    taken: AtomicU64,
    /// Which of this portal's features there are.
    version: u32,
}

/// A request that its thread works on.
struct Job {
    bus: Connection,
    desk: Arc<Desk>,
    peer: OwnedUniqueName,
    path: OwnedObjectPath,
    closed: Arc<AtomicBool>,
}

impl Portal {
    /// Flatpak lets every app call what is under `org.freedesktop.portal`.
    pub const fn name() -> &'static str {
        "org.freedesktop.portal.losos.Packages"
    }

    pub const fn path() -> &'static str {
        "/org/freedesktop/portal/losos/Packages"
    }

    /// Serves it for as long as the connection it gives is there. The builder
    /// takes the name once it hears calls: the bus hands over the call that
    /// started this program at once, and one nobody hears gets no answer.
    ///
    /// # Errors
    /// If the bus does not give it its name.
    pub fn serve(desk: Desk) -> zbus::Result<Connection> {
        let portal = Self {
            desk: Arc::new(desk),
            taken: AtomicU64::new(0),
            version: 1,
        };
        Builder::session()?
            .serve_at(Self::path(), portal)?
            .name(Self::name())?
            .build()
    }

    pub fn connect() -> zbus::Result<Connection> {
        Builder::session()?.build()
    }

    /// The path of a request, as every portal makes one: an app can listen
    /// there before it asks.
    pub fn request_path(peer: &str, token: &str) -> String {
        let peer = peer.trim_start_matches(':').replace('.', "_");
        format!("/org/freedesktop/portal/desktop/request/{peer}/{token}")
    }

    fn token(&self, options: &HashMap<String, OwnedValue>) -> fdo::Result<String> {
        let Some(token) = options.get("handle_token") else {
            let number = self.taken.fetch_add(1, Ordering::Relaxed);
            return Ok(format!("losos_packages_{number}"));
        };
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        <&str>::try_from(token)
            .ok()
            .filter(|token| (1..=64).contains(&token.len()) && token.chars().all(plain))
            .map(str::to_owned)
            .ok_or_else(|| fdo::Error::InvalidArgs("handle_token".to_owned()))
    }
}

#[zbus::interface(name = "org.freedesktop.portal.losos.Packages")]
impl Portal {
    /// Opens the package in the system it is for, once the person says yes.
    async fn open_file(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
        parent_window: String,
        file: zvariant::OwnedFd,
        options: HashMap<String, OwnedValue>,
    ) -> fdo::Result<OwnedObjectPath> {
        let nobody = || fdo::Error::AccessDenied("nobody asks".to_owned());
        let peer: OwnedUniqueName = header.sender().ok_or_else(nobody)?.to_owned().into();
        let path = Self::request_path(peer.as_str(), &self.token(&options)?);
        let path =
            OwnedObjectPath::try_from(path).map_err(|e| fdo::Error::InvalidArgs(e.to_string()))?;
        let closed = Arc::new(AtomicBool::new(false));
        let request = Request::new(peer.clone(), Arc::clone(&closed));
        if !bus.object_server().at(&path, request).await? {
            return Err(fdo::Error::InvalidArgs("handle_token is in use".to_owned()));
        }
        let job = Job {
            bus: bus.clone().into(),
            desk: Arc::clone(&self.desk),
            peer,
            path: path.clone(),
            closed,
        };
        let package = File::from(OwnedFd::from(file));
        thread::spawn(move || job.run(package, parent_window));
        Ok(path)
    }

    #[zbus(property(emits_changed_signal = "const"), name = "version")]
    fn version(&self) -> u32 {
        self.version
    }
}

impl Job {
    fn run(&self, package: File, window: String) {
        let done = Origin::of(&self.bus, &self.peer).and_then(|origin| {
            let wish = Wish::new(package, origin, window);
            self.desk.open(&wish, &|| self.is_over())
        });
        if let Err(e) = self.answer(&done) {
            warn!(error = %e, "answering a request");
        }
        if let Err(e) = self.bus.object_server().remove::<Request, _>(&self.path) {
            warn!(error = %e, "ending a request");
        }
    }

    /// Whether the program that asked closed the request, or has gone.
    fn is_over(&self) -> bool {
        let is_there = || DBusProxy::new(&self.bus)?.name_has_owner(self.peer.as_ref().into());
        self.closed.load(Ordering::Relaxed) || !is_there().unwrap_or(true)
    }

    /// The numbers are the ones of every portal: done, refused, and ended in
    /// another way.
    fn answer(&self, done: &Result<System, Problem>) -> zbus::Result<()> {
        let (response, key, word) = match done {
            Ok(system) => (0_u32, "system", system.name()),
            Err(why @ Problem::Refused) => (1, "reason", why.reason()),
            Err(why) => (2, "reason", why.reason()),
        };
        let results = HashMap::from([(key, Value::from(word))]);
        self.bus.emit_signal(
            Some(self.peer.as_ref()),
            &self.path,
            "org.freedesktop.portal.Request",
            "Response",
            &(response, results),
        )
    }
}

#[cfg(test)]
mod tests;
