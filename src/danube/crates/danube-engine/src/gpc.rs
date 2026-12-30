//! Global Privacy Control: the extension that signs every request, and
//! where the browser finds it. WPE WebKit 2.54 has no setting for the signal,
//! so danube-gpc, a web process extension, sends it (its own documentation
//! says how). WebKit loads every library in one directory into each web
//! process, so that directory holds that library alone.

use std::env;
use std::path::PathBuf;

use danube_webkit::WebContext;
use tracing::{info, warn};

/// Where the extension is looked for, in order.
pub struct Gpc;

impl Gpc {
    /// The library's file name.
    fn library() -> &'static str {
        "libdanube_gpc.so"
    }

    /// The directory with the library: `DANUBE_EXTENSIONS_DIR`, for a build
    /// that puts it somewhere else, or `lib/danube` beside
    /// the directory this program is in (`/usr/local/bin/danube` and
    /// `/usr/local/lib/danube`, or a Nix output's `bin` and `lib/danube`).
    fn directory() -> Option<PathBuf> {
        let beside = env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("lib/danube")));
        let overridden = env::var_os("DANUBE_EXTENSIONS_DIR").map(PathBuf::from);
        Self::first_with_library(overridden.into_iter().chain(beside))
    }

    /// The first of `dirs` that holds the library, as an absolute path.
    fn first_with_library(dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
        dirs.into_iter()
            .find(|dir| dir.join(Self::library()).is_file())
            .and_then(|dir| dir.canonicalize().ok())
    }

    /// Has `context`'s web processes load the extension. Without it pages
    /// get neither half of the signal, which is logged.
    pub fn enable(context: &WebContext) {
        let Some(dir) = Self::directory() else {
            warn!(
                library = Self::library(),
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
mod tests;
