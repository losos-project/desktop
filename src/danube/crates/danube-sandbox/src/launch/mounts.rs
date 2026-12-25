//! Where bwrap's mounts and Hakoniwa's differ: binds to leave out and
//! folders to make first.

use std::path::Path;

use crate::{Op, Plan};

/// Whether an earlier bind of the plan already shows `dest`: an ancestor
/// bound from the same path with the same flags. WebKit binds the
/// D-Bus proxy's own binary inside the /nix/store it also binds; bwrap
/// takes that, but Hakoniwa creates every file bind's target first and
/// fails on a file it cannot open for writing (exit 125), so the
/// redundant bind is left out instead.
pub(super) fn shown_by_ancestor(plan: &Plan, src: &str, dest: &str, ro: bool, dev: bool) -> bool {
    src == dest
        && plan.ops.iter().any(|op| match op {
            Op::Bind {
                src: s,
                dest: d,
                ro: r,
                dev: v,
                ..
            } => {
                s == d
                    && d != dest
                    && Path::new(dest).starts_with(d)
                    && (*r, *v) == (ro, dev)
                    && Path::new(s).exists()
            }
            _ => false,
        })
}

/// The folder a symlink goes in, when nothing else in the plan makes it.
/// WebKit asks for `/var/run` with no `/var`; bwrap makes the folder, but
/// Hakoniwa's symlink fails without it (exit 125). The root is an empty
/// tmpfs, so making it there is all bwrap does too.
pub(super) fn unmade_parent(plan: &Plan, link: &str) -> Option<String> {
    let parent = Path::new(link).parent()?;
    if parent == Path::new("/") {
        return None;
    }
    let made = plan.ops.iter().any(|op| {
        let dest = match op {
            Op::Bind { src, dest, .. } if Path::new(src).exists() => dest,
            Op::Tmpfs(dest) | Op::Proc(dest) | Op::Dev(dest) | Op::Dir(dest) => dest,
            _ => return false,
        };
        parent.starts_with(dest)
    });
    (!made).then(|| parent.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bind_inside_the_same_bind_is_left_out() {
        let bind = |path: &str, ro| Op::Bind {
            src: path.into(),
            dest: path.into(),
            ro,
            dev: false,
            optional: false,
        };
        let plan = Plan {
            ops: vec![bind("/", true), bind("/nix/store/x/bin/proxy", true)],
            ..Plan::default()
        };
        assert!(shown_by_ancestor(
            &plan,
            "/nix/store/x/bin/proxy",
            "/nix/store/x/bin/proxy",
            true,
            false
        ));
        // Not the bind itself, nor one with other flags.
        assert!(!shown_by_ancestor(&plan, "/", "/", true, false));
        assert!(!shown_by_ancestor(
            &plan,
            "/nix/store/x/bin/proxy",
            "/nix/store/x/bin/proxy",
            false,
            false
        ));
    }

    #[test]
    fn a_symlink_gets_its_folder_unless_the_plan_makes_it() {
        let link = |link: &str| Op::Symlink {
            target: "../run".into(),
            link: link.into(),
        };
        let plan = Plan {
            ops: vec![link("/var/run"), Op::Tmpfs("/tmp".into()), link("/tmp/x/y")],
            ..Plan::default()
        };
        assert_eq!(unmade_parent(&plan, "/var/run").as_deref(), Some("/var"));
        assert_eq!(unmade_parent(&plan, "/tmp/x/y"), None);
        assert_eq!(unmade_parent(&plan, "/lib64"), None);
    }
}
