//! The numbers the kernel knows everything here by.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::place::Place;
use crate::real::Real;
use losos_asking::AppId;

/// What a number stands for.
#[derive(Clone)]
pub enum Node {
    /// The top, which has `by-app`.
    Top,
    /// `by-app`, which opens every app's name and lists none.
    Apps,
    /// On the way to an app's folders. An empty path is where it begins.
    Way(AppId, PathBuf),
    /// One of the person's folders, for one app.
    Folder(Arc<Place>, Real),
    /// Something in one.
    Inside(Arc<Place>, Real),
}

impl Node {
    /// The person's folder this is or is in, and the file itself.
    pub fn real(&self) -> Option<(&Arc<Place>, &Real)> {
        match self {
            Self::Folder(place, real) | Self::Inside(place, real) => Some((place, real)),
            Self::Top | Self::Apps | Self::Way(..) => None,
        }
    }
}

/// What makes two finds the same thing.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Identity {
    Way(AppId, PathBuf),
    Folder(Arc<Place>),
    Inside(Arc<Place>, (u64, u64)),
}

struct Known {
    node: Node,
    identity: Option<Identity>,
    /// How often the kernel was given the number and has not forgotten it.
    given: u64,
}

pub struct Nodes {
    known: HashMap<u64, Known>,
    numbers: HashMap<Identity, u64>,
    last: u64,
}

impl Default for Nodes {
    fn default() -> Self {
        let fixed = |node| Known {
            node,
            identity: None,
            given: 0,
        };
        Self {
            known: HashMap::from([(1, fixed(Node::Top)), (Self::APPS, fixed(Node::Apps))]),
            numbers: HashMap::new(),
            last: Self::APPS,
        }
    }
}

impl Nodes {
    /// The number of `by-app`.
    pub const APPS: u64 = 2;

    pub fn get(&self, number: u64) -> Option<&Node> {
        self.known.get(&number).map(|known| &known.node)
    }

    /// The number for `node`, which the kernel is given once more. One that
    /// it knows keeps its number.
    pub fn give(&mut self, node: Node) -> Option<u64> {
        let identity = match &node {
            Node::Top | Node::Apps => return None,
            Node::Way(app, at) => Identity::Way(app.clone(), at.clone()),
            Node::Folder(place, _) => Identity::Folder(Arc::clone(place)),
            Node::Inside(place, real) => Identity::Inside(Arc::clone(place), real.identity().ok()?),
        };
        let last = &mut self.last;
        let number = *self.numbers.entry(identity.clone()).or_insert_with(|| {
            *last += 1;
            *last
        });
        let known = self.known.entry(number).or_insert_with(|| Known {
            node: node.clone(),
            identity: Some(identity),
            given: 0,
        });
        // The person may have put another folder where this one was.
        if let Node::Folder(..) = node {
            known.node = node;
        }
        known.given += 1;
        Some(number)
    }

    /// The kernel no longer knows `number`, `times` of the times it was given.
    /// The app's folders keep theirs, because a running app has them mounted.
    pub fn forget(&mut self, number: u64, times: u64) {
        let Some(known) = self.known.get_mut(&number) else {
            return;
        };
        known.given = known.given.saturating_sub(times);
        if known.given == 0 && matches!(known.node, Node::Inside(..)) {
            if let Some(identity) = self.known.remove(&number).and_then(|known| known.identity) {
                self.numbers.remove(&identity);
            }
        }
    }
}
