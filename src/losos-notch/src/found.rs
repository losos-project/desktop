//! What the search found, kept so that there is only one for each laptop.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{error::Error, laptop::Laptop};

pub struct Found {
    /// The notch's width, which derisk reads.
    width: PathBuf,
    /// The laptop that it is of: a disk can move to another one.
    model: PathBuf,
}

impl Found {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            width: folder.join("width"),
            model: folder.join("model"),
        }
    }

    pub fn is_for(&self, laptop: &Laptop) -> bool {
        fs::read_to_string(&self.model).is_ok_and(|model| model == laptop.to_string())
    }

    /// The model comes last, so that a stop in between means another search.
    pub fn keep(&self, laptop: &Laptop, width: usize) -> Result<(), Error> {
        let write = |file: &PathBuf, text: String| {
            fs::write(file, text).map_err(|error| Error::File(file.clone(), error))
        };
        write(&self.width, width.to_string())?;
        write(&self.model, laptop.to_string())
    }
}
