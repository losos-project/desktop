//! Global Privacy Control: the extension that signs every request, and
//! where the browser finds it.
//!
//! WPE WebKit 2.54 has no setting for the signal, so danube-gpc, a web
//! process extension in this workspace, sends `Sec-GPC: 1` with every request
//! and defines `navigator.globalPrivacyControl` in every frame (its own
//! documentation says how). WebKit loads every library in one directory
//! into each web process, so that directory holds that library alone.

use std::env;
use std::path::PathBuf;

use tracing::{info, warn};

use super::WebContext;

/// Where the extension is looked for, in order.
pub struct Gpc;

impl Gpc {
    /// The library's file name.
    const LIBRARY: &'static str = "libdanube_gpc.so";
    /// A directory holding it, for a build that puts it somewhere else.
    const OVERRIDE: &'static str = "DANUBE_EXTENSIONS_DIR";

    /// The directory with the library: the override, or `lib/danube` beside
    /// the directory this program is in (`/usr/local/bin/danube` and
    /// `/usr/local/lib/danube`, or a Nix output's `bin` and `lib/danube`).
    fn directory() -> Option<PathBuf> {
        let beside = env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("lib/danube")));
        let overridden = env::var_os(Self::OVERRIDE).map(PathBuf::from);
        Self::first_with_library(overridden.into_iter().chain(beside))
    }

    /// The first of `dirs` that holds the library, as an absolute path.
    fn first_with_library(dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
        dirs.into_iter()
            .find(|dir| dir.join(Self::LIBRARY).is_file())
            .and_then(|dir| dir.canonicalize().ok())
    }

    /// Has `context`'s web processes load the extension. Without it pages
    /// get neither half of the signal, which is logged.
    pub fn enable(context: &WebContext) {
        let Some(dir) = Self::directory() else {
            warn!(
                library = Self::LIBRARY,
                "Global Privacy Control is on, but the extension is missing; pages are not told"
            );
            return;
        };
        info!(dir = %dir.display(), "Global Privacy Control is on");
        context.add_path_to_sandbox(&dir, true);
        context.set_extensions_directory(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_directory_with_the_library_wins() {
        let root = env::temp_dir().join(format!("danube-gpc-test-{}", std::process::id()));
        let (empty, full) = (root.join("empty"), root.join("full"));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&full).unwrap();
        std::fs::write(full.join(Gpc::LIBRARY), b"").unwrap();
        let found = Gpc::first_with_library([root.join("missing"), empty, full.clone()]);
        assert_eq!(found, full.canonicalize().ok());
        assert_eq!(Gpc::first_with_library([root.join("missing")]), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
