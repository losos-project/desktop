//! What an app ships that makes machine code while it runs (docs/jit.md).

use serde::Serialize;

use crate::{app::App, elf::Elf};

/// Known by the names of its programs and libraries. `LuaJIT`, Node.js and
/// Qt's `WebEngine` are not here: LosOS has them do without.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    /// Java, which may already.
    Java,
    /// Firefox's engine, which may too.
    Firefox,
    Dotnet,
    Mono,
    Wine,
    /// The JavaScript runtimes Deno and Bun.
    Deno,
    Qemu,
}

impl Engine {
    /// Those in an app, each once.
    pub fn all(app: &App) -> Vec<Self> {
        let mut engines: Vec<_> = app.files().iter().filter_map(Self::of).collect();
        engines.sort_unstable();
        engines.dedup();
        engines
    }

    fn of(elf: &Elf) -> Option<Self> {
        let file = elf.path().rsplit('/').next()?;
        let names = |names: &[&str]| names.contains(&file);
        let starts = |starts: &[&str]| starts.iter().any(|start| file.starts_with(start));
        if names(&["libjvm.so"]) {
            Some(Self::Java)
        } else if names(&["libxul.so"]) {
            Some(Self::Firefox)
        } else if names(&["libclrjit.so", "libcoreclr.so"]) {
            Some(Self::Dotnet)
        } else if starts(&[
            "libmonosgen-2.0",
            "libmonobdwgc-2.0",
            "libmono-2.0",
            "mono-sgen",
        ]) {
            Some(Self::Mono)
        } else if names(&["wine", "wine64", "wineserver", "ntdll.so"]) {
            Some(Self::Wine)
        } else if names(&["deno", "bun"]) {
            Some(Self::Deno)
        } else if starts(&["qemu-system-"]) {
            Some(Self::Qemu)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
