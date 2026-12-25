//! The Hakoniwa container a [`Plan`] describes: its namespaces, mounts,
//! Landlock rules and seccomp filter.

use std::path::Path;

use hakoniwa::landlock::{CompatMode, FsAccess, Resource, Ruleset};
use hakoniwa::seccomp::{Action, Filter};
use hakoniwa::{Container, MountOptions, Namespace, Runctl};
use tracing::{debug, warn};

use super::mounts::{shown_by_ancestor, unmade_parent};
use crate::{Access, Op, Plan, Unshare};

/// The plan's Landlock rules for paths the container will have: those that
/// exist here, where the container's mounts come from, and those the plan
/// mounts something at. Hakoniwa resolves every rule's path inside the
/// container and refuses to start ("landlock path must be exist") when one
/// is missing, and a plan can name a path a session lacks: a machine has no
/// /dev/dri, a system without 32-bit graphics no /run/opengl-driver-32, a
/// new user none of ~/.icons or derisk's folders. Such a path is not
/// bound either, so there is nothing behind it for a rule to allow.
fn landlock_rules(plan: &Plan) -> impl Iterator<Item = &(String, Access)> {
    plan.landlock.iter().filter(|(path, _)| {
        let mounted = plan.ops.iter().any(|op| match op {
            Op::Bind { src, dest, .. } => dest == path && Path::new(src).exists(),
            Op::Tmpfs(dest) | Op::Proc(dest) | Op::Dev(dest) | Op::Dir(dest) => dest == path,
            Op::File { dest, .. } => dest == path,
            Op::Symlink { .. } => false,
        });
        let kept = mounted || Path::new(path).exists();
        if !kept {
            debug!(%path, "missing; no Landlock rule");
        }
        kept
    })
}

pub(super) fn container(plan: &Plan) -> Container {
    let mut c = Container::new();
    // `new` also makes a PID namespace and mounts /proc; a plan that wants
    // neither says so by not asking.
    if !plan.unshare.contains(&Unshare::Pid) {
        c.share(Namespace::Pid);
    }
    for ns in &plan.unshare {
        c.unshare(match ns {
            Unshare::Pid => Namespace::Pid,
            Unshare::Ipc => Namespace::Ipc,
            Unshare::Net => Namespace::Network,
            Unshare::Uts => Namespace::Uts,
            Unshare::Cgroup => Namespace::Cgroup,
        });
    }
    // Bind mounts in a user namespace keep the flags the host mount has
    // locked (nosuid, nodev, ...); MountFallback adds them rather than fail.
    c.runctl(Runctl::MountFallback);

    let mut proc_mounted = plan.unshare.contains(&Unshare::Pid);
    for op in &plan.ops {
        match op {
            Op::Bind {
                src,
                dest,
                ro,
                dev,
                optional,
            } => {
                if !Path::new(src).exists() {
                    if !optional {
                        warn!(%src, "missing; not bound");
                    }
                    continue;
                }
                if shown_by_ancestor(plan, src, dest, *ro, *dev) {
                    debug!(%dest, "already shown by an earlier bind");
                    continue;
                }
                let mut options = MountOptions::BIND | MountOptions::REC;
                if *ro {
                    options |= MountOptions::RDONLY;
                }
                if !*dev {
                    options |= MountOptions::NOSUID | MountOptions::NODEV;
                }
                c.mount(src, dest, "", options, None);
            }
            Op::Symlink { target, link } => {
                if let Some(parent) = unmade_parent(plan, link) {
                    c.dir(&parent, 0o755);
                }
                c.symlink(target, link);
            }
            Op::Tmpfs(dest) => {
                c.tmpfsmount(dest);
            }
            Op::Proc(dest) => {
                if dest != "/proc" || !proc_mounted {
                    c.procfsmount(dest);
                    proc_mounted = true;
                }
            }
            Op::Dev(dest) => {
                c.devfsmount(dest);
            }
            Op::Dir(dest) => {
                c.dir(dest, 0o755);
            }
            Op::File { dest, contents } => {
                c.file(dest, contents);
            }
        }
    }

    if !plan.landlock.is_empty() {
        let mut ruleset = Ruleset::default();
        // Relax: an older kernel gets as much of Landlock as it has,
        // instead of no browser.
        ruleset.restrict(Resource::FS, CompatMode::Relax);
        for (path, access) in landlock_rules(plan) {
            let mode = match access {
                Access::Read => FsAccess::R | FsAccess::X,
                Access::Device => FsAccess::R | FsAccess::W | FsAccess::X,
                Access::Write => FsAccess::R | FsAccess::W | FsAccess::X,
            };
            ruleset.allow_path(path, mode);
        }
        c.landlock_ruleset(ruleset);
    }

    if !plan.deny_syscalls.is_empty() {
        let mut filter = Filter::new(Action::Allow);
        for syscall in &plan.deny_syscalls {
            filter.add_rule(Action::Errno(libc::EPERM), syscall);
        }
        c.seccomp_filter(filter);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landlock_rules_leave_out_missing_paths() {
        let here = std::env::temp_dir().to_string_lossy().into_owned();
        let gone = format!("{here}/danube-landlock-missing-{}", std::process::id());
        let plan = Plan {
            landlock: vec![(here.clone(), Access::Read), (gone, Access::Read)],
            ..Plan::default()
        };
        let kept: Vec<&str> = landlock_rules(&plan).map(|(p, _)| p.as_str()).collect();
        assert_eq!(kept, [here.as_str()]);
    }
}
