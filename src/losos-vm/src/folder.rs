//! Folders that virtiofsd serves, plugged into a running machine.

use std::path::Path;

use serde_json::json;

use crate::{Error, Monitor, Result};

/// A folder whose virtiofsd listens at a socket the machine's user may open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Folder<'a> {
    tag: &'a str,
    socket: &'a Path,
}

impl<'a> Folder<'a> {
    /// The folder served at `socket`, which the machine mounts by `tag`.
    #[must_use]
    pub fn new(tag: &'a str, socket: &'a Path) -> Folder<'a> {
        Folder { tag, socket }
    }

    /// What QEMU calls its end of the connection with virtiofsd.
    fn link(self) -> String {
        format!("folder-{}", self.tag)
    }
}

impl Monitor {
    /// Plugs `folder` in. One that is in already is left alone.
    ///
    /// # Errors
    /// Nothing serves it, QEMU refuses, or has no free port for it.
    pub fn plug_folder(&mut self, folder: Folder) -> Result<()> {
        if self.has_folder(folder.tag)? {
            return Ok(());
        }
        // The connection, if an earlier call was ended before the folder was in.
        self.hang_up(folder)?;
        let plugged = self.connect(folder).and_then(|()| {
            self.plug_into_free_port(&json!({
                "driver": "vhost-user-fs-pci", "id": folder.tag,
                "chardev": folder.link(), "tag": folder.tag,
            }))
        });
        if plugged.is_err() {
            self.hang_up(folder)?;
        }
        plugged
    }

    /// Whether the folder the machine knows by `tag` is in.
    ///
    /// # Errors
    /// QEMU stops answering.
    pub fn has_folder(&mut self, tag: &str) -> Result<bool> {
        self.has(tag)
    }

    fn connect(&mut self, folder: Folder) -> Result<()> {
        let address = json!({ "type": "unix", "data": { "path": folder.socket } });
        self.run(
            "chardev-add",
            &json!({
                "id": folder.link(),
                "backend": {
                    "type": "socket",
                    "data": { "addr": address, "server": false },
                },
            }),
        )
        .map(drop)
    }

    /// Ends the connection with `folder`'s virtiofsd, if there is one.
    fn hang_up(&mut self, folder: Folder) -> Result<()> {
        match self.run("chardev-remove", &json!({ "id": folder.link() })) {
            // QEMU has no class of its own for a chardev it does not know.
            Err(Error::Refused { description, .. }) if description.contains("not found") => Ok(()),
            hung_up => hung_up.map(drop),
        }
    }
}
