//! Reading a [`Plan`] from the arguments WebKit gives bwrap.

use std::collections::VecDeque;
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

/// bwrap's arguments, taken from the front.
struct Arguments(VecDeque<String>);

impl Arguments {
    /// The `N` arguments that belong to `option`.
    fn take<const N: usize>(&mut self, option: &str) -> Result<[String; N], Error> {
        let missing = || Error::MissingArgument(option.to_owned(), N);
        if self.0.len() < N {
            return Err(missing());
        }
        let taken: Vec<String> = self.0.drain(..N).collect();
        taken.try_into().map_err(|_| missing())
    }

    /// The one argument that belongs to `option`.
    fn one(&mut self, option: &str) -> Result<String, Error> {
        let [argument] = self.take(option)?;
        Ok(argument)
    }

    /// The descriptor that belongs to `option`.
    fn fd(&mut self, option: &str) -> Result<RawFd, Error> {
        take_fd(&self.one(option)?)
    }

    /// Puts the NUL-separated arguments in `bytes` in front of what is left,
    /// as bwrap reads them.
    fn insert(&mut self, bytes: &[u8]) {
        for argument in bytes.split(|b| *b == 0).rev().filter(|a| !a.is_empty()) {
            self.0
                .push_front(String::from_utf8_lossy(argument).into_owned());
        }
    }
}

impl Plan {
    /// Reads the arguments WebKit's `BubblewrapLauncher` gives bwrap: options,
    /// `--args FD` for more options NUL-separated in a sealed memfd, then
    /// `--` and the program. Only what WebKit uses is implemented.
    ///
    /// # Errors
    /// For anything else, rather than silently a weaker sandbox, and when an
    /// argument or the program is missing or a descriptor cannot be read.
    pub fn from_bwrap_args(args: impl IntoIterator<Item = String>) -> Result<Self, Error> {
        let mut plan = Plan::default();
        let mut arguments = Arguments(args.into_iter().collect());
        while let Some(option) = arguments.0.pop_front() {
            if option == "--" {
                plan.program = arguments.0.into();
                break;
            }
            plan.read_option(&option, &mut arguments)?;
        }
        if plan.program.is_empty() {
            return Err(Error::NoProgram);
        }
        plan.confine_writes();
        Ok(plan)
    }

    fn read_option(&mut self, option: &str, arguments: &mut Arguments) -> Result<(), Error> {
        match option {
            "--args" => {
                let more = read_fd(arguments.fd(option)?)?;
                arguments.insert(&more);
            }
            // Hakoniwa's container always dies with the launcher, and
            // the launcher with WebKit (launch.rs).
            "--die-with-parent" | "--new-session" | "--unshare-user" | "--unshare-user-try" => {}
            "--unshare-pid" => self.unshare.push(Unshare::Pid),
            "--unshare-ipc" => self.unshare.push(Unshare::Ipc),
            "--unshare-net" => self.unshare.push(Unshare::Net),
            "--unshare-uts" => self.unshare.push(Unshare::Uts),
            "--unshare-cgroup" | "--unshare-cgroup-try" => self.unshare.push(Unshare::Cgroup),
            "--unshare-all" => self.unshare.extend([
                Unshare::Pid,
                Unshare::Ipc,
                Unshare::Net,
                Unshare::Uts,
                Unshare::Cgroup,
            ]),
            "--bind" | "--bind-try" | "--ro-bind" | "--ro-bind-try" | "--dev-bind"
            | "--dev-bind-try" => {
                let [src, dest] = arguments.take(option)?;
                self.ops.push(Op::Bind {
                    src,
                    dest,
                    ro: option.starts_with("--ro-"),
                    dev: option.starts_with("--dev-"),
                    optional: option.ends_with("-try"),
                });
            }
            "--symlink" => {
                let [target, link] = arguments.take(option)?;
                self.ops.push(Op::Symlink { target, link });
            }
            "--tmpfs" => self.ops.push(Op::Tmpfs(arguments.one(option)?)),
            "--proc" => self.ops.push(Op::Proc(arguments.one(option)?)),
            "--dev" => self.ops.push(Op::Dev(arguments.one(option)?)),
            "--dir" => self.ops.push(Op::Dir(arguments.one(option)?)),
            "--ro-bind-data" | "--bind-data" | "--file" => {
                let [fd, dest] = arguments.take(option)?;
                let contents = read_fd(take_fd(&fd)?)?;
                let contents = String::from_utf8_lossy(&contents).into_owned();
                self.ops.push(Op::File { dest, contents });
            }
            "--setenv" => {
                let [name, value] = arguments.take(option)?;
                self.env.push((name, Some(value)));
            }
            "--unsetenv" => self.env.push((arguments.one(option)?, None)),
            "--chdir" => self.chdir = Some(arguments.one(option)?),
            "--seccomp" => self.seccomp_bpf = Some(read_fd(arguments.fd(option)?)?),
            "--info-fd" => {
                let fd = arguments.fd(option)?;
                self.info_fd = Some(fd);
                self.consumed_fds.push(fd);
            }
            _ => return Err(Error::Unknown(option.to_owned())),
        }
        Ok(())
    }

    /// Landlock over what WebKit set up, which bwrap has no equivalent of:
    /// the program may read and run whatever is in its sandbox, and write
    /// only where WebKit made it writable. Here rather than over the whole
    /// browser (browser.rs), which would forbid this sandbox.
    fn confine_writes(&mut self) {
        self.landlock.push(("/".into(), Access::Read));
        let writable = self.ops.iter().filter_map(|op| match op {
            Op::Bind {
                dest,
                ro: false,
                dev: false,
                ..
            }
            | Op::Tmpfs(dest) => Some((dest.clone(), Access::Write)),
            Op::Bind {
                dest,
                ro: false,
                dev: true,
                ..
            }
            | Op::Dev(dest) => Some((dest.clone(), Access::Device)),
            _ => None,
        });
        self.landlock.extend(writable);
    }
}
