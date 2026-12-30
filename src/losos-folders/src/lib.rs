//! `losos-folders`: a person's folders as a Flatpak app sees them, behind a
//! question (docs/flatpak-folders.md).
//!
//! No Flatpak app here has the person's files (docs/flatpak-sandbox.md). For
//! an app that was published to have some, Flatpak puts the folders of this
//! file system in the app's home, from `by-app/<app>`. Their names are there
//! to see. The first time the app looks into one, the kernel's request waits
//! here while the portal machine asks the person, and the answer is kept in
//! the permission store.
//!
//! | Module | Knows |
//! | --- | --- |
//! | `app`, `keyfile`, `home`, `wants`, `plan` | which folders an app has here |
//! | `caller`, `place`, `answers`, `desk`, `store` | who asks, and what the person said |
//! | `nodes`, `real`, `handles`, `view`, `gate`, `settle`, `folders` | the file system |

pub mod answers;
mod app;
mod caller;
pub mod desk;
mod folders;
mod gate;
mod handles;
mod home;
mod keyfile;
mod nodes;
pub mod place;
mod plan;
mod real;
mod settle;
pub mod store;
pub mod view;
mod wants;

pub use app::{AppId, Installations};
pub use gate::Folders;
