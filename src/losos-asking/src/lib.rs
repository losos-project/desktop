//! Asking the person whether an app may do something: which Flatpak app it
//! is, and a yes or no in the desktop's own dialog.

mod app;
mod asker;
mod keyfile;
mod question;

pub use app::{AppId, Installations};
pub use asker::Asker;
pub use keyfile::KeyFile;
pub use question::Question;
