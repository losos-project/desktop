//! What stays with an app until the last of its programs has ended.

use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

use miette::{IntoDiagnostic, Result};
use rustix::io::Errno;
use rustix::process::{
    Pid, Signal, WaitOptions, WaitStatus, getpid, kill_process, set_child_subreaper, wait,
};
use rustix::thread::{CapabilitySet, CapabilitySets, set_capabilities};

use crate::terminal::Terminal;

/// An app's first program may start the rest and end, as VS Code's does.
/// Flatpak's `flatpak run` ends with it, and the sandbox goes on until its
/// last program ends. That then is a child of this program's.
#[derive(Debug, Default)]
pub struct Keeper {
    /// Programs that are not the app's, by their numbers.
    beside: Vec<u32>,
    terminal: Option<Terminal>,
}

impl Keeper {
    /// Takes in what loses its parent from now on.
    pub fn new() -> Result<Self> {
        set_child_subreaper(Some(getpid())).into_diagnostic()?;
        Ok(Self::default())
    }

    /// Has the app end without `program`, which was started for it.
    pub fn beside(&mut self, program: u32) {
        self.beside.push(program);
    }

    /// Lends the app the terminal, if there is one.
    pub fn in_terminal(&mut self, terminal: Option<Terminal>) {
        self.terminal = terminal;
    }

    /// Ends the app and this program once `launcher` has ended, whatever
    /// ended it.
    pub fn ends_with(launcher: UnixStream) {
        thread::spawn(move || {
            let _ = Self::give_up_rights();
            let _ = std::io::copy(&mut &launcher, &mut std::io::sink());
            loop {
                let children = Self::children();
                if children.is_empty() {
                    std::process::exit(1);
                }
                // The first program of a sandbox takes all of it along, and
                // what it leaves comes here.
                for child in children {
                    let _ = kill_process(child, Signal::KILL);
                }
                thread::sleep(Duration::from_millis(2));
            }
        });
    }

    /// For the thread that calls it, over the namespaces it is in.
    pub fn give_up_rights() -> Result<()> {
        let none = CapabilitySet::empty();
        let sets = CapabilitySets {
            effective: none,
            permitted: none,
            inheritable: none,
        };
        set_capabilities(None, sets).into_diagnostic()
    }

    /// Runs `app` until nothing of it is left, and reports how its first
    /// program ended.
    pub fn run(self, app: &mut Command) -> Result<ExitCode> {
        let first = Pid::from_child(&app.process_group(0).spawn().into_diagnostic()?);
        if let Some(terminal) = &self.terminal {
            terminal.lend(first);
        }
        let mut code = ExitCode::FAILURE;
        loop {
            match wait(WaitOptions::UNTRACED) {
                Ok(Some((_, status))) if status.stopped() => {
                    if self.terminal.is_some() {
                        Terminal::go_on(first);
                    }
                    continue;
                }
                Ok(Some((child, status))) if child == first => code = Self::code(status),
                Ok(_) => {}
                Err(Errno::INTR) => continue,
                // There is none left.
                Err(_) => return Ok(code),
            }
            let mut children = Self::children().into_iter();
            if children.all(|child| self.beside.contains(&Self::number(child))) {
                return Ok(code);
            }
        }
    }

    /// As a shell reports it.
    fn code(status: WaitStatus) -> ExitCode {
        let signal = || status.terminating_signal().map(|signal| 128 + signal);
        let code = status.exit_status().or_else(signal);
        code.and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from)
    }

    const fn number(process: Pid) -> u32 {
        process.as_raw_nonzero().get().cast_unsigned()
    }

    /// The kernel lists them by the thread that has them.
    fn children() -> Vec<Pid> {
        let threads = std::fs::read_dir("/proc/self/task").into_iter();
        let listed = threads.flatten().flatten().filter_map(|thread| {
            let children = std::fs::read_to_string(thread.path().join("children")).ok()?;
            let numbers = children.split_whitespace().map(str::parse);
            Some(
                numbers
                    .flatten()
                    .filter_map(Pid::from_raw)
                    .collect::<Vec<_>>(),
            )
        });
        listed.flatten().collect()
    }
}
