//! Reading a [`Plan`] from the arguments WebKit gives bwrap.

use std::fs::File;
use std::io::Read;
use std::os::fd::{FromRawFd, RawFd};

use crate::{Access, Error, Op, Plan, Unshare};

fn take_fd(arg: &str) -> Result<RawFd, Error> {
    arg.parse::<RawFd>()
        .ok()
        .filter(|fd| *fd >= 0)
        .ok_or_else(|| Error::BadFd(arg.to_owned()))
}

/// Reads all of an inherited descriptor and closes it.
fn read_fd(fd: RawFd) -> Result<Vec<u8>, Error> {
    // SAFETY: WebKit passed us this descriptor to read, and nothing else
    // here uses it.
    let mut file = unsafe { File::from_raw_fd(fd) };
    let mut out = Vec::new();
    file.read_to_end(&mut out)
        .map_err(|e| Error::Read(format!("descriptor {fd}"), e))?;
    Ok(out)
}

impl Plan {
    /// Reads the arguments WebKit's BubblewrapLauncher gives bwrap: options,
    /// `--args FD` for more options NUL-separated in a sealed memfd, then
    /// `--` and the program. Only what WebKit uses is implemented; anything
    /// else is an error rather than silently a weaker sandbox.
    pub fn from_bwrap_args(args: impl IntoIterator<Item = String>) -> Result<Self, Error> {
        let mut plan = Plan::default();
        let mut queue: std::collections::VecDeque<String> = args.into_iter().collect();
        while let Some(arg) = queue.pop_front() {
            let mut take = |n: usize| -> Result<Vec<String>, Error> {
                if queue.len() < n {
                    return Err(Error::MissingArgument(arg.clone(), n));
                }
                Ok(queue.drain(..n).collect())
            };
            match arg.as_str() {
                "--" => {
                    plan.program = queue.drain(..).collect();
                    break;
                }
                "--args" => {
                    let fd = take_fd(&take(1)?[0])?;
                    let bytes = read_fd(fd)?;
                    let more: Vec<String> = bytes
                        .split(|b| *b == 0)
                        .filter(|a| !a.is_empty())
                        .map(|a| String::from_utf8_lossy(a).into_owned())
                        .collect();
                    // In front of what is left, as bwrap reads them.
                    for (i, a) in more.into_iter().enumerate() {
                        queue.insert(i, a);
                    }
                }
                // Hakoniwa's container always dies with the launcher, and
                // the launcher with WebKit (launch.rs).
                "--die-with-parent" | "--new-session" | "--unshare-user" | "--unshare-user-try" => {
                }
                "--unshare-pid" => plan.unshare.push(Unshare::Pid),
                "--unshare-ipc" => plan.unshare.push(Unshare::Ipc),
                "--unshare-net" => plan.unshare.push(Unshare::Net),
                "--unshare-uts" => plan.unshare.push(Unshare::Uts),
                "--unshare-cgroup" | "--unshare-cgroup-try" => plan.unshare.push(Unshare::Cgroup),
                "--unshare-all" => plan.unshare.extend([
                    Unshare::Pid,
                    Unshare::Ipc,
                    Unshare::Net,
                    Unshare::Uts,
                    Unshare::Cgroup,
                ]),
                "--bind" | "--bind-try" | "--ro-bind" | "--ro-bind-try" | "--dev-bind"
                | "--dev-bind-try" => {
                    let v = take(2)?;
                    plan.ops.push(Op::Bind {
                        src: v[0].clone(),
                        dest: v[1].clone(),
                        ro: arg.starts_with("--ro-"),
                        dev: arg.starts_with("--dev-"),
                        optional: arg.ends_with("-try"),
                    });
                }
                "--symlink" => {
                    let v = take(2)?;
                    plan.ops.push(Op::Symlink {
                        target: v[0].clone(),
                        link: v[1].clone(),
                    });
                }
                "--tmpfs" => plan.ops.push(Op::Tmpfs(take(1)?.remove(0))),
                "--proc" => plan.ops.push(Op::Proc(take(1)?.remove(0))),
                "--dev" => plan.ops.push(Op::Dev(take(1)?.remove(0))),
                "--dir" => plan.ops.push(Op::Dir(take(1)?.remove(0))),
                "--ro-bind-data" | "--bind-data" | "--file" => {
                    let v = take(2)?;
                    let fd = take_fd(&v[0])?;
                    let contents = String::from_utf8_lossy(&read_fd(fd)?).into_owned();
                    plan.ops.push(Op::File {
                        dest: v[1].clone(),
                        contents,
                    });
                }
                "--setenv" => {
                    let v = take(2)?;
                    plan.env.push((v[0].clone(), Some(v[1].clone())));
                }
                "--unsetenv" => plan.env.push((take(1)?.remove(0), None)),
                "--chdir" => plan.chdir = Some(take(1)?.remove(0)),
                "--seccomp" => {
                    let fd = take_fd(&take(1)?[0])?;
                    plan.seccomp_bpf = Some(read_fd(fd)?);
                }
                "--info-fd" => {
                    let fd = take_fd(&take(1)?[0])?;
                    plan.info_fd = Some(fd);
                    plan.consumed_fds.push(fd);
                }
                _ => return Err(Error::Unknown(arg)),
            }
        }
        if plan.program.is_empty() {
            return Err(Error::NoProgram);
        }
        // Landlock over what WebKit set up, which bwrap has no equivalent
        // of: the program may read and run whatever is in its sandbox, and
        // write only where WebKit made it writable. Here rather than over
        // the whole browser (browser.rs), which would forbid this sandbox.
        plan.landlock.push(("/".into(), Access::Read));
        let writable: Vec<(String, Access)> = plan
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Bind {
                    dest,
                    ro: false,
                    dev,
                    ..
                } => Some((
                    dest.clone(),
                    if *dev { Access::Device } else { Access::Write },
                )),
                Op::Tmpfs(dest) => Some((dest.clone(), Access::Write)),
                Op::Dev(dest) => Some((dest.clone(), Access::Device)),
                _ => None,
            })
            .collect();
        plan.landlock.extend(writable);
        Ok(plan)
    }
}
