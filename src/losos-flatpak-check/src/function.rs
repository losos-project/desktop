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

    /// The functions that take back what this one gives out; none for one
    /// that gives out nothing. The compiler calls the sized `delete` or the
    /// plain one, so both have to fit.
    pub fn counterparts(&self) -> Vec<Self> {
        let names: &[&str] = match self.name() {
            "malloc" | "calloc" | "realloc" | "memalign" | "aligned_alloc" | "posix_memalign"
            | "valloc" | "pvalloc" => &["free"],
            // std::nothrow_t chooses no other heap; std::align_val_t does
            // have a `delete` of its own.
            name if name.starts_with("_Zn") => {
                match (name.starts_with("_Znw"), name.contains("St11align_val_t")) {
                    (true, false) => &["_ZdlPv", "_ZdlPvm"],
                    (true, true) => &["_ZdlPvSt11align_val_t", "_ZdlPvmSt11align_val_t"],
                    (false, false) => &["_ZdaPv", "_ZdaPvm"],
                    (false, true) => &["_ZdaPvSt11align_val_t", "_ZdaPvmSt11align_val_t"],
                }
            }
            _ => &[],
        };
        names.iter().map(|&name| Self(name.to_owned())).collect()
    }

    /// What libstdc++'s version of an operator calls: the one with fewer
    /// parameters, the array's calls the single one's, and that the C library.
    pub fn underlying(&self) -> Self {
        let name = &self.0;
        let plain = name.replace("RKSt9nothrow_t", "");
        let without_size = plain.replacen("Pvm", "Pv", 1);
        let single = without_size
            .replacen("_Zna", "_Znw", 1)
            .replacen("_Zda", "_Zdl", 1);
        let next = [plain, without_size, single]
            .into_iter()
            .find(|next| next != name);
        Self(next.unwrap_or_else(|| {
            let function = if name.starts_with("_Zd") {
                "free"
            } else if name.contains("St11align_val_t") {
                "aligned_alloc"
            } else {
                "malloc"
            };
            function.to_owned()
        }))
    }
}
