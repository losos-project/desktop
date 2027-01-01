//! Where the programs and their libraries are.

use std::path::Path;

use crate::{Access, Plan};

impl Plan {
    /// Shows every program and library, read-only. `NixOS` has them in the Nix
    /// store; Arch, which the Danube machine runs, has them in `/usr`, and
    /// finds them through the three links beside it.
    pub(super) fn show_programs(&mut self) {
        for path in ["/nix/store", "/usr", "/bin", "/lib", "/lib64"] {
            self.bind(Path::new(path), Access::Read, true);
        }
    }
}

#[cfg(test)]
mod tests;
