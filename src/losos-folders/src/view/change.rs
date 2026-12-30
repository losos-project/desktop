//! What an app changes in a folder, if it was not published only to read it.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

use fuser::{Errno, FileAttr, OpenFlags, RenameFlags, SetAttr};

use super::View;
use crate::handles::Handle;
use crate::nodes::Node;
use crate::real::{Outcome, Real};

impl View {
    pub(crate) fn change(&self, number: u64, to: &SetAttr, open: Option<u64>) -> Outcome<FileAttr> {
        let real = self.writable(number)?;
        let open = open.and_then(|open| self.handle(open).ok());
        real.change(to, open.as_ref().and_then(|open| open.file().ok()))?;
        real.attr(number)
    }

    pub(crate) fn make_folder(&self, parent: u64, name: &OsStr, mode: u16) -> Outcome<FileAttr> {
        self.writable(parent)?.make_folder(name, mode)?;
        self.lookup(parent, name)
    }

    pub(crate) fn make_link(&self, parent: u64, name: &OsStr, to: &Path) -> Outcome<FileAttr> {
        self.writable(parent)?.make_link(name, to)?;
        self.lookup(parent, name)
    }

    pub(crate) fn remove(&self, parent: u64, name: &OsStr, folder: bool) -> Outcome<()> {
        self.writable(parent)?.remove(name, folder)
    }

    pub(crate) fn rename(
        &self,
        (parent, name): (u64, &OsStr),
        (into, to): (u64, &OsStr),
        how: RenameFlags,
    ) -> Outcome<()> {
        self.writable(parent)?
            .rename(name, &self.writable(into)?, to, how)
    }

    pub(crate) fn create(
        &self,
        (parent, name): (u64, &OsStr),
        mode: u16,
        flags: OpenFlags,
    ) -> Outcome<(FileAttr, u64)> {
        let node = self.node(parent)?;
        let (place, _) = node.real().ok_or(Errno::EROFS)?;
        let file = self.writable(parent)?.create(name, mode, flags)?;
        let attr = self.give(Node::Inside(Arc::clone(place), Real::of(&file)?))?;
        Ok((attr, self.handles().add(Handle::File(file))))
    }

    /// The file, if the app may change it or what is in it.
    pub(super) fn writable(&self, number: u64) -> Outcome<Real> {
        match self.node(number)?.real() {
            Some((place, real)) if !place.read_only => Ok(real.clone()),
            _ => Err(Errno::EROFS),
        }
    }
}
