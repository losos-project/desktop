//! The files machine's drives, for Files and a terminal, and root's half that
//! hands it the PC's own (docs/files-machine.md).

use std::process::ExitCode;

use losos_files::{FilesMachine, Hold, Opening};
use losos_trace::Stderr;
use miette::{miette, Result};

/// The program.
struct Main;

impl Main {
    fn run(args: &[&str]) -> Result<ExitCode> {
        match args {
            ["list"] => Self::pass_on(&["files-list"]),
            ["eject", name] => Self::pass_on(&["files-eject", name]),
            ["drives"] => {
                Opening::offered()?
                    .iter()
                    .for_each(|drive| println!("{drive}"));
                Ok(ExitCode::SUCCESS)
            }
            ["open", device] => {
                println!("{}", Opening::of(device)?.open()?.display());
                Ok(ExitCode::SUCCESS)
            }
            ["hold", device] => Hold::take(device)?.keep().map(|()| ExitCode::SUCCESS),
            ["release", device] => Hold::release(device).map(|()| ExitCode::SUCCESS),
            _ => Err(miette!(
                "usage: losos-files list | eject <name> | drives | open <device>"
            )),
        }
    }

    fn pass_on(call: &[&str]) -> Result<ExitCode> {
        let status = FilesMachine.pass_on(call)?;
        let code = status.code().and_then(|code| u8::try_from(code).ok());
        Ok(ExitCode::from(code.unwrap_or(1)))
    }
}

fn main() -> ExitCode {
    Stderr::init("info");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Main::run(&args).unwrap_or_else(|error| {
        eprintln!("{error:?}");
        ExitCode::FAILURE
    })
}
