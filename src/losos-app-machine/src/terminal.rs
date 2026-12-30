//! The terminal an app was started in.

use std::io::{stdin, stdout};
use std::os::fd::{AsFd, OwnedFd};

use miette::{IntoDiagnostic, Result};
use nix::sys::signal::{SigSet, Signal as Blocked};
use rustix::process::{Pid, Signal, getpgrp, kill_process_group};
use rustix::termios::{isatty, tcgetpgrp, tcsetpgrp};

/// Only one group of programs reads what is typed in a terminal, and gets
/// its Ctrl-C. Flatpak puts an app into a group of its own, so that is
/// lent the terminal, as a shell does it.
#[derive(Debug)]
pub struct Terminal {
    tty: OwnedFd,
    /// The launcher's group, which has it otherwise.
    launcher: Pid,
}

impl Terminal {
    /// The terminal, for a launcher that has all of it: one in a pipe
    /// shares it with the other programs there.
    pub fn of_the_launcher() -> Result<Option<Self>> {
        let launcher = getpgrp();
        let whole = isatty(stdin()) && isatty(stdout());
        if !whole || tcgetpgrp(stdin()).ok() != Some(launcher) {
            return Ok(None);
        }
        // The kernel stops who gives a terminal away that it has not itself.
        SigSet::from(Blocked::SIGTTOU)
            .thread_block()
            .into_diagnostic()?;
        let tty = stdin().as_fd().try_clone_to_owned().into_diagnostic()?;
        Ok(Some(Self { tty, launcher }))
    }

    /// To the group that `app` leads.
    pub fn lend(&self, app: Pid) {
        let _ = tcsetpgrp(&self.tty, app);
    }

    /// Has the app go on that stopped: Ctrl-Z does not reach the launcher,
    /// which the shell waits for, and nobody could start the app again.
    pub fn go_on(app: Pid) {
        let _ = kill_process_group(app, Signal::CONT);
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = tcsetpgrp(&self.tty, self.launcher);
    }
}
