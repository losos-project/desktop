//! What the apps have open. The answer counts for as long: once the person
//! takes a folder back, its open files are shut as well.

use std::sync::{Arc, Mutex};

use fuser::{Errno, FileType, OpenAccMode, OpenFlags};
use rustix::fs::StatVfs;

use super::{Access, View};
use crate::handles::{Handle, Listed};
use crate::nodes::{Node, Nodes};
use crate::real::{Outcome, Real};

impl View {
    pub(crate) fn open(&self, number: u64, flags: OpenFlags) -> Outcome<u64> {
        let reads = flags.acc_mode() == OpenAccMode::O_RDONLY;
        let real = if reads {
            self.real(number)?
        } else {
            self.writable(number)?
        };
        // The kernel opens anything else itself, a pipe for one.
        if real.attr(number)?.kind != FileType::RegularFile {
            return Err(Errno::EINVAL);
        }
        Ok(self.handles().add(Handle::File(real.open_as(flags)?)))
    }

    pub(crate) fn open_folder(&self, number: u64) -> Outcome<u64> {
        let handle = match self.node(number)? {
            Node::Top => Handle::Way(Arc::new(vec![Self::listed(Nodes::APPS, "by-app".as_ref())])),
            Node::Apps => Handle::Way(Arc::default()),
            Node::Way(app, at) => {
                let names = self.plan(&app)?.names(&at);
                Handle::Way(Arc::new(
                    names
                        .iter()
                        .map(|name| Self::listed(number, name))
                        .collect(),
                ))
            }
            Node::Folder(_, real) | Node::Inside(_, real) => {
                Handle::Folder(real.open_as(OpenFlags(0))?, Mutex::default())
            }
        };
        Ok(self.handles().add(handle))
    }

    pub(crate) fn space(&self, number: u64) -> Outcome<StatVfs> {
        match self.node(number)?.real() {
            Some((_, real)) => real.space(),
            None => rustix::fs::statvfs(&self.home).map_err(Real::errno),
        }
    }

    /// The file `number`, open as `open`.
    fn file(&self, (number, open): (u64, u64)) -> Outcome<Arc<Handle>> {
        match self.access(number) {
            Access::Open => self.handle(open),
            Access::Shut | Access::Ask(_) => Err(Errno::EACCES),
        }
    }

    pub(super) fn handle(&self, open: u64) -> Outcome<Arc<Handle>> {
        self.handles().get(open)
    }

    pub(crate) fn read(&self, file: (u64, u64), from: u64, size: u32) -> Outcome<Vec<u8>> {
        self.file(file)?.read(from, size)
    }

    pub(crate) fn write(&self, file: (u64, u64), from: u64, data: &[u8]) -> Outcome<u32> {
        self.file(file)?.write(from, data)
    }

    pub(crate) fn sync(&self, open: u64, only_data: bool) -> Outcome<()> {
        let handle = self.handle(open)?;
        let file = handle.file()?;
        Ok(if only_data {
            file.sync_data()
        } else {
            file.sync_all()
        }?)
    }

    /// The folder's names, and the place in them to go on from.
    pub(crate) fn names(&self, open: u64, from: u64) -> Outcome<(Arc<Vec<Listed>>, u64)> {
        Ok((self.handle(open)?.names(from == 0)?, from))
    }

    pub(crate) fn close(&self, open: u64) -> Outcome<()> {
        self.handles().close(open)
    }
}
