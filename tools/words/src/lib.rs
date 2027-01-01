//! What stands between the text in the code and its translations
//! (docs/translations.md): [`Sources`] has the text that is there,
//! [`Catalogue`] the translations that are there, [`Task`] is what a
//! translator gets, and [`Answer`] what came back.

mod answer;
mod catalogue;
mod language;
mod literal;
mod sources;
mod task;

pub use answer::Answer;
pub use catalogue::{Catalogue, Entries};
pub use language::Language;
pub use literal::{Line, Literal};
pub use sources::{Sources, Text};
pub use task::{Item, Task};
