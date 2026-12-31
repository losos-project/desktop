//! What is in a folder, some at a time.

use std::{
    fs::{self, ReadDir},
    path::PathBuf,
};

use crate::{attributes::Attributes, codes::Answer, place::Place, reply::Reply, status::Status};

/// A folder that is being read.
#[derive(Debug)]
pub enum Folder {
    Files(Box<ReadDir>),
    Drives(Vec<PathBuf>),
}

/// A file's name and what it is.
type Named = (Vec<u8>, Attributes);

impl Folder {
    /// How many names go in one answer.
    const fn piece() -> usize {
        128
    }

    pub fn open(place: &Place) -> Result<Self, Status> {
        if place.is_top() {
            return Ok(Self::Drives(Place::drives()));
        }
        Ok(Self::Files(Box::new(fs::read_dir(place.path()?)?)))
    }

    pub fn read(&mut self, id: u32) -> Reply {
        let names: Vec<Named> = match self {
            Self::Files(files) => files
                .by_ref()
                .filter_map(|file| {
                    let file = file.ok()?;
                    let about = file.metadata().ok()?;
                    let name = Place::link_text(file.file_name().as_ref());
                    Some((name, Attributes::of(&about)))
                })
                .take(Self::piece())
                .collect(),
            Self::Drives(drives) => std::mem::take(drives)
                .into_iter()
                .filter_map(|drive| {
                    let about = Attributes::of(&fs::metadata(&drive).ok()?);
                    let text = Place::link_text(&drive);
                    let name = text.split(|byte| *byte == b'/').nth(1)?;
                    Some((name.to_vec(), about))
                })
                .collect(),
        };
        if names.is_empty() {
            return Status::End.reply(id);
        }
        Self::names(id, &names)
    }

    /// The answer that has names. Each comes twice, the second time as a
    /// line for people, which nobody reads.
    pub fn names(id: u32, names: &[Named]) -> Reply {
        let count = u32::try_from(names.len()).unwrap_or(u32::MAX);
        let start = Reply::answer(Answer::Names, id).number(count);
        names.iter().fold(start, |reply, (name, about)| {
            about.write(reply.text(name).text(name))
        })
    }
}
