//! A command that runs on the computer for one that waits in the container.

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use miette::{Context, IntoDiagnostic, Result};
use rustix::process::{Pid, Signal, kill_process_group};

use crate::files::Files;
use crate::request::{Reply, Request};

/// Whether anyone waits, and what for.
#[derive(Clone, Debug, Default)]
pub struct Waits(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    over: bool,
    program: Option<Pid>,
}

impl Waits {
    /// Until `caller` ends. Ctrl-C ends it, and with it what runs here.
    pub fn of(caller: &UnixStream) -> Result<Self> {
        let waits = Self::default();
        let mut caller = caller.try_clone().into_diagnostic()?;
        let end = waits.clone();
        thread::spawn(move || {
            let _ = caller.read(&mut [0]);
            end.change(|state| state.over = true);
        });
        Ok(waits)
    }

    pub fn over(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).over
    }

    /// Ends the program, if there is one that nobody waits for.
    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut state);
        if state.over
            && let Some(program) = state.program.take()
        {
            let _ = kill_process_group(program, Signal::TERM);
        }
    }

    pub fn run(
        &self,
        program: &Path,
        folder: &Path,
        request: &Request,
        files: Files,
    ) -> Result<Reply> {
        let [input, output, errors] = files.each();
        let mut program = Command::new(program)
            .args(request.words())
            .current_dir(folder)
            .envs(request.harmless())
            // `less` and editors can start a shell, which would be one
            // outside of the container.
            .envs([("PAGER", "cat"), ("SYSTEMD_PAGER", "cat")])
            .envs([("EDITOR", "false"), ("VISUAL", "false")])
            .stdin(input)
            .stdout(output)
            .stderr(errors)
            .process_group(0)
            .spawn()
            .into_diagnostic()
            .wrap_err_with(|| format!("starting {}", request.name()))?;
        let group = Pid::from_child(&program);
        self.change(|state| state.program = Some(group));
        let status = program.wait().into_diagnostic();
        // Its number may be another program's from here on.
        self.change(|state| state.program = None);
        let status = status?;
        let code = status.code().or(status.signal().map(|s| 128 + s));
        let code = code.and_then(|code| u8::try_from(code).ok());
        Ok(Reply::Ended(code.unwrap_or(1)))
    }
}

#[cfg(test)]
mod tests;
