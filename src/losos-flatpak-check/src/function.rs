//! The functions that give out and take back memory.

use serde::{Deserialize, Serialize};

/// Who provides a function where no allocator replaces it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    /// The C library.
    Libc,
    /// libstdc++, whose operators call the C library's functions, or
    /// whichever allocator stands in for them.
    Cxx,
    /// No library of the runtime: an allocator's own additions.
    Allocator,
}

/// A memory function, by its symbol name.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Function(String);

impl Function {
    /// The function a symbol names, or none when it is not about memory.
    pub fn named(symbol: &[u8]) -> Option<Self> {
        let name = std::str::from_utf8(symbol).ok()?;
        let known = Self::is_operator(name)
            || matches!(
                name,
                "malloc"
                    | "calloc"
                    | "realloc"
                    | "free"
                    | "cfree"
                    | "memalign"
                    | "aligned_alloc"
                    | "posix_memalign"
                    | "valloc"
                    | "pvalloc"
                    | "malloc_usable_size"
                    | "malloc_get_state"
                    | "malloc_set_state"
                    | "free_sized"
                    | "free_aligned_sized"
                    | "malloc_object_size"
                    | "malloc_object_size_fast"
            );
        known.then(|| Self(name.to_owned()))
    }

    /// `operator new`, `new[]`, `delete` and `delete[]`, as C++ names them.
    fn is_operator(name: &str) -> bool {
        ["_Znw", "_Zna", "_Zdl", "_Zda"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    }

    /// The symbol's name.
    pub fn name(&self) -> &str {
        &self.0
    }

    /// Who provides it without the preloaded allocator. The `_sized` ones are
    /// the C library's since 2.43, and older runtimes call neither. The
    /// preload's go to the program's own `free`, as they do.
    pub fn origin(&self) -> Origin {
        if Self::is_operator(&self.0) {
            Origin::Cxx
        } else if self.0.starts_with("malloc_object") {
            Origin::Allocator
        } else {
            Origin::Libc
        }
    }

    /// The function that takes back what this one gives out; none for one
    /// that gives out nothing.
    pub fn counterpart(&self) -> Option<Self> {
        let name = match self.name() {
            "malloc" | "calloc" | "realloc" | "memalign" | "aligned_alloc" | "posix_memalign"
            | "valloc" | "pvalloc" => "free".to_owned(),
            // The size and std::nothrow_t parameters choose no other heap;
            // std::align_val_t does have a `delete` of its own.
            name if name.starts_with("_Znw") || name.starts_with("_Zna") => {
                let delete = if name.starts_with("_Znw") {
                    "_ZdlPv"
                } else {
                    "_ZdaPv"
                };
                let aligned = name.contains("St11align_val_t");
                format!("{delete}{}", if aligned { "St11align_val_t" } else { "" })
            }
            _ => return None,
        };
        Some(Self(name))
    }

    /// The C function libstdc++'s version of an operator calls.
    pub fn underlying(&self) -> Self {
        let name = if self.0.starts_with("_Zd") {
            "free"
        } else if self.0.contains("St11align_val_t") {
            "aligned_alloc"
        } else {
            "malloc"
        };
        Self(name.to_owned())
    }
}
