//! The folders of programs that a sandbox shows.

use crate::{Op, Plan};

#[test]
fn programs_of_nixos_and_of_arch_are_there_and_cannot_be_changed() {
    let mut plan = Plan::default();
    plan.show_programs();
    for folder in ["/nix/store", "/usr", "/lib64"] {
        assert!(
            plan.ops.iter().any(|op| matches!(op,
                Op::Bind { dest, ro: true, .. } if dest == folder)),
            "{folder} is missing or writable"
        );
    }
}
