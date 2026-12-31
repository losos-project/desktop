//! What is on the image of a disc, without mounting it.

use std::fs::File;

mod iso;
mod udf;

use crate::holds::Holds;

use iso::Iso;
use udf::Udf;

/// A file or a folder on a disc.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Node<P> {
    name: String,
    /// Where a folder's own list is.
    folder: Option<P>,
}

/// A disc's way of listing files.
trait Listing: Sized {
    /// Where a folder's list is.
    type Place;

    fn of(file: &File) -> Option<Self>;

    fn root(&self) -> Self::Place;

    fn list(&self, file: &File, folder: &Self::Place) -> Vec<Node<Self::Place>>;
}

/// The names on a disc, as deep as installers are looked for.
#[derive(Clone, Debug, Default)]
pub struct Disc(Vec<String>);

impl Disc {
    /// More than any disc has at its top, and little enough to be read at
    /// once.
    pub const fn longest() -> usize {
        1 << 20
    }

    pub const fn sector() -> u64 {
        2048
    }

    /// The disc in `file`, if it is one. Microsoft's have UDF, and beside it
    /// an older list with a note that says so.
    pub fn of(file: &File) -> Option<Self> {
        let names = Self::names::<Udf>(file).or_else(|| Self::names::<Iso>(file))?;
        Some(Self(names))
    }

    pub fn holds(&self) -> Holds {
        Holds::disc(&self.0)
    }

    fn names<L: Listing>(file: &File) -> Option<Vec<String>> {
        let disc = L::of(file)?;
        let mut names = Vec::new();
        let mut left = vec![(String::new(), disc.root(), 1)];
        while let Some((above, place, depth)) = left.pop() {
            for node in disc.list(file, &place) {
                let name = format!("{above}{}", node.name);
                match node.folder {
                    Some(folder) => {
                        let name = format!("{name}/");
                        // A disc that lists itself inside itself ends too.
                        if depth < Holds::depth() && left.len() < 1000 {
                            left.push((name.clone(), folder, depth + 1));
                        }
                        names.push(name);
                    }
                    None => names.push(name),
                }
            }
        }
        Some(names)
    }
}

#[cfg(test)]
mod tests;
