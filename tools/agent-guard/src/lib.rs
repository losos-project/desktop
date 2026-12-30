//! A coding agent in CI reads text that strangers can shape, such as a build
//! log. No check finds every instruction hidden in one, so the jobs give the
//! agent nothing to misuse, and this crate is what stands before and after
//! it: [`Task`] on the way in, [`Patch`] on the way out.

mod changes;
mod letters;
mod outcome;
mod patch;
mod phrase;
mod place;
mod reader;
mod task;
mod text;

pub use outcome::Outcome;
pub use patch::Patch;
pub use task::Task;
