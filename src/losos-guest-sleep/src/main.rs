//! Puts the systems that app support runs to sleep when nobody uses them,
//! which gives their memory back to this PC (docs/guest-sleep.md). `watch`
//! does so for ever. `wake` wakes one, or all. `using` wakes one and becomes
//! a command, for as long as which it stays awake.

mod focus;
mod load;
mod rest;
mod running;
mod swap;
mod system;
mod watch;

use std::{
    os::unix::process::CommandExt as _,
    process::{Command, ExitCode},
};

use rustix::io::{FdFlags, fcntl_setfd};

use crate::{system::System, watch::Watch};

/// What this program is asked to do.
struct Order(Vec<String>);

impl Order {
    fn obey(&self) -> Option<Result<(), String>> {
        let words: Vec<&str> = self.0.iter().map(String::as_str).collect();
        match *words.as_slice() {
            ["watch"] => Watch::default().run(),
            ["wake"] => Some(System::all().into_iter().try_for_each(Self::wake)),
            ["wake", name] => Some(Self::wake(System::named(name)?)),
            ["using", name, program, ..] => {
                let system = System::named(name)?;
                Some(Self::using(system, program, &words[3..]))
            }
            _ => None,
        }
    }

    fn wake(system: System) -> Result<(), String> {
        let woken = system.sleep().wake();
        woken.map_err(|why| format!("{} does not wake: {why}", system.key()))
    }

    /// Becomes `program`, whose lock it then is: the system is in use until
    /// the last process that has it from `program` is gone.
    fn using(system: System, program: &str, args: &[&str]) -> Result<(), String> {
        // Without it the system may fall asleep, but the program runs.
        let held = system.sleep().hold();
        if let Ok(held) = &held {
            let _ = fcntl_setfd(held.file(), FdFlags::empty());
        }
        let error = Command::new(program).args(args).exec();
        Err(format!("{program} would not run: {error}"))
    }
}

fn main() -> ExitCode {
    match Order(std::env::args().skip(1).collect()).obey() {
        Some(Ok(())) => ExitCode::SUCCESS,
        Some(Err(why)) => {
            eprintln!("losos-guest-sleep: {why}");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("usage: losos-guest-sleep watch | wake [SYSTEM] | using SYSTEM COMMAND...");
            ExitCode::from(2)
        }
    }
}
