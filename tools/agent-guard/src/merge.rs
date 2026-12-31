//! What an agent made of a merge with conflicts (tools/agent/merge/start).

use crate::changes::Staged;
use crate::marks::Marked;
use crate::outcome::Outcome;
use crate::patch::Patch;
use crate::place::Place;

/// The files of a merge, staged in a repository whose HEAD has git's marks
/// around what is in conflict.
#[derive(Debug)]
pub struct Merge {
    patch: Patch,
    /// The files that had marks, before and after.
    marked: Vec<Marked>,
    /// Those in conflict without marks, as when one side removed the file.
    unmarked: Vec<String>,
}

impl Merge {
    /// The merge that is staged in `repository`.
    ///
    /// # Errors
    /// When git cannot read it.
    pub fn staged(repository: &str) -> Result<Self, String> {
        let staged = Staged::of(repository);
        let marked = staged.marked()?.into_iter().map(|path| {
            let (before, after) = (staged.before(&path)?, staged.after(&path)?);
            Ok(Marked::new(path, before, after))
        });
        Ok(Self {
            marked: marked.collect::<Result<_, String>>()?,
            unmarked: staged.unmarked()?,
            patch: Patch::staged(repository)?,
        })
    }

    /// The paths it touches, one per line, or why a person has to do this.
    ///
    /// Where only people change something, the agent may still choose between
    /// the lines of the two sides, as both of them are people's.
    #[must_use]
    pub fn outcome(self) -> Outcome {
        let mut reasons = Vec::new();
        for path in &self.unmarked {
            if let Some(place) = Place::of(path) {
                let what = "changed on one side, and moved or removed on the other";
                reasons.push(format!("`{path}` is {}, {what}", place.name()));
            }
        }
        let mut chosen = Vec::new();
        for file in &self.marked {
            let path = file.path();
            if file.is_open() {
                reasons.push(format!("`{path}` still has a conflict"));
            } else if let Some(place) = Place::of(path) {
                if file.is_chosen() {
                    chosen.push(path.to_owned());
                } else {
                    let what = "and this is more than a choice between the two sides' lines";
                    reasons.push(format!("`{path}` is {}, {what}", place.name()));
                    chosen.push(path.to_owned());
                }
            }
        }
        match self.patch.merging(chosen).outcome() {
            Outcome::Refused(more) => reasons.extend(more),
            passed if reasons.is_empty() => return passed,
            Outcome::Passed(_) => {}
        }
        Outcome::Refused(reasons)
    }
}
