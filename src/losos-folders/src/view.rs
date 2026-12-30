//! What each request of the kernel's comes to.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fuser::{Errno, FileAttr, FileType};

use crate::answers::Answers;
use crate::handles::{Handles, Listed};
use crate::home::Home;
use crate::nodes::{Node, Nodes};
use crate::place::Place;
use crate::plan::{Entry, Plan};
use crate::real::{Outcome, Real};
use losos_asking::{AppId, Installations};

mod attributes;
mod change;
mod open;

/// The person's folders, as every app sees them.
pub struct View {
    home: PathBuf,
    /// Where the person's settings are, their folders' names among them.
    config: PathBuf,
    installed: Arc<Installations>,
    answers: Arc<Answers>,
    nodes: Mutex<Nodes>,
    handles: Mutex<Handles>,
}

/// Whether a request may go on.
pub enum Access {
    Open,
    Shut,
    /// Only the person can say.
    Ask(Arc<Place>),
}

impl View {
    #[must_use]
    pub fn new(
        home: PathBuf,
        config: PathBuf,
        installed: Arc<Installations>,
        answers: Arc<Answers>,
    ) -> Self {
        let (nodes, handles) = (Mutex::default(), Mutex::default());
        Self {
            home,
            config,
            installed,
            answers,
            nodes,
            handles,
        }
    }

    pub(crate) fn answers(&self) -> &Arc<Answers> {
        &self.answers
    }

    /// Whether what is behind `number` is the app's to have. A question
    /// starts at the folder itself: past it, there was an answer once.
    pub(crate) fn access(&self, number: u64) -> Access {
        let Ok(node) = self.node(number) else {
            return Access::Shut;
        };
        let Some((place, _)) = node.real() else {
            return Access::Open;
        };
        match (self.answers.known(place), &node) {
            (Some(true), _) => Access::Open,
            (None, Node::Folder(..)) => Access::Ask(Arc::clone(place)),
            _ => Access::Shut,
        }
    }

    pub(crate) fn lookup(&self, parent: u64, name: &OsStr) -> Outcome<FileAttr> {
        let node = match self.node(parent)? {
            Node::Top if name == "by-app" => return Ok(Self::way(Nodes::APPS)),
            Node::Top => return Err(Errno::ENOENT),
            Node::Apps => {
                let app = AppId::new(name).ok_or(Errno::ENOENT)?;
                self.plan(&app)?;
                Node::Way(app, PathBuf::new())
            }
            Node::Way(app, at) => self.step(app, at.join(name))?,
            Node::Folder(place, real) | Node::Inside(place, real) => {
                Node::Inside(place, real.child(name)?)
            }
        };
        self.give(node)
    }

    /// Where `at` leads in the tree of `app`.
    fn step(&self, app: AppId, at: PathBuf) -> Outcome<Node> {
        match self.plan(&app)?.entry(&at).ok_or(Errno::ENOENT)? {
            Entry::Way => Ok(Node::Way(app, at)),
            Entry::Folder { read_only } => {
                let real = self.home().real(&at).ok_or(Errno::ENOENT)?;
                let folder = at.to_str().ok_or(Errno::ENOENT)?.to_owned();
                let place = Place {
                    app,
                    folder,
                    read_only,
                };
                Ok(Node::Folder(Arc::new(place), Real::open(&real)?))
            }
        }
    }

    /// Tells the kernel of `node`.
    fn give(&self, node: Node) -> Outcome<FileAttr> {
        let real = node.real().map(|(_, real)| real.clone());
        let number = self.nodes().give(node).ok_or(Errno::EIO)?;
        real.map_or_else(|| Ok(Self::way(number)), |real| real.attr(number))
    }

    pub(crate) fn forget(&self, number: u64, times: u64) {
        self.nodes().forget(number, times);
    }

    pub(crate) fn link_target(&self, number: u64) -> Outcome<Vec<u8>> {
        self.real(number)?.target()
    }

    fn listed(number: u64, name: &OsStr) -> Listed {
        Listed {
            number,
            kind: FileType::Directory,
            name: name.to_owned(),
        }
    }

    fn node(&self, number: u64) -> Outcome<Node> {
        self.nodes().get(number).cloned().ok_or(Errno::ESTALE)
    }

    fn real(&self, number: u64) -> Outcome<Real> {
        let node = self.node(number)?;
        node.real()
            .map(|(_, real)| real.clone())
            .ok_or(Errno::EINVAL)
    }

    /// The home as it is now: the person may have moved a folder.
    fn home(&self) -> Home {
        Home::new(self.home.clone(), &self.config)
    }

    fn plan(&self, app: &AppId) -> Outcome<Plan> {
        Plan::of(app, &self.installed, &self.home()).ok_or(Errno::ENOENT)
    }

    fn nodes(&self) -> MutexGuard<'_, Nodes> {
        self.nodes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn handles(&self) -> MutexGuard<'_, Handles> {
        self.handles.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
