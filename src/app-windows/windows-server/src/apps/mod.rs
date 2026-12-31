//! The guest's apps, as Windows' own Start menu has them (`Get-StartApps`):
//! the desktop programs and the Store's apps alike.
//!
//! An app's id is its identity in Windows: the app's user model ID for a
//! Store app, the program's path for a desktop one, with anything a desktop
//! file name cannot hold turned into `_`.

mod clipboard;
mod disc;
mod icon;
mod identify;
mod list;
mod opens;
mod system;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

pub use clipboard::Clipboard;
pub use disc::Disc;
pub use system::System;

/// What Windows knows of an app besides its icon.
#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    /// What `shell:AppsFolder\` takes to start it.
    pub target: String,
    /// The program's whole path, for a desktop app.
    pub path: Option<String>,
    /// The endings of the files it opens, such as `.docx`.
    pub opens: Vec<String>,
}

impl App {
    /// The program's file name, lower case, for a desktop app.
    pub fn exe(&self) -> Option<String> {
        let name = Path::new(self.path.as_ref()?).file_name()?;
        Some(name.to_string_lossy().to_lowercase())
    }
}

/// The apps, read from Windows at most once a minute, and their icons.
pub struct Apps {
    table: Mutex<Option<(Instant, Vec<App>)>>,
    icons: Mutex<HashMap<String, Option<String>>>,
}

impl Apps {
    pub fn new() -> Self {
        Apps {
            table: Mutex::new(None),
            icons: Mutex::new(HashMap::new()),
        }
    }

    /// An id from Windows' name for the app: letters, digits and `-_.`.
    pub fn sanitize(name: &str) -> String {
        name.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }
}
