//! The files machine's drives, for Files and a terminal, and root's half that
//! hands it the PC's own (docs/files-machine.md).

use std::path::Path;
use std::process::ExitCode;

use losos_files::{Disc, Drawer, FilesMachine, Hold, Opening};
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
            ["open", image] if image.contains('/') => {
                println!("{}", Disc::of(Path::new(image))?.open()?.display());
                Ok(ExitCode::SUCCESS)
            }
            ["open", device] => {
                println!("{}", Opening::of(device)?.open()?.display());
                Ok(ExitCode::SUCCESS)
            }
            ["hold", device] => Hold::take(device)?.keep().map(|()| ExitCode::SUCCESS),
            ["release", device] => Hold::release(device).map(|()| ExitCode::SUCCESS),
            ["hold-disc"] => Drawer::of_unit()?.serve().map(|()| ExitCode::SUCCESS),
            ["release-disc"] => Drawer::of_unit().map(|drawer| {
                drawer.empty();
                ExitCode::SUCCESS
            }),
            ["lock"] => {
                FilesMachine.lock();
                Ok(ExitCode::SUCCESS)
            }
            _ => Err(miette!(
                "usage: losos-files list | eject <name> | drives | open <device or disc image>"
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
