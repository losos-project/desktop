//! `losos-windows-installer.exe`: install LosOS beside Windows.
//!
//! Run on Windows, it checks the machine can dual-boot, asks how much space
//! to give LosOS, shrinks C: by that much, writes the newest signed release
//! into the space, and adds Limine, which then offers LosOS and Windows at
//! every start. `--uninstall` takes all of that back.
//!
//! On Linux it does the same install into a disk image laid out like a
//! Windows disk (`--image`), which is how it is tested.
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

use miette::{IntoDiagnostic, Result};
use tracing_subscriber::EnvFilter;

#[cfg(unix)]
mod image_install;
mod options;
#[cfg(windows)]
mod platform;
mod settings;

#[cfg(unix)]
use image_install::image_install;
use options::parse;

fn ask(question: &str) -> Result<String> {
    print!("{question} ");
    io::stdout().flush().into_diagnostic()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).into_diagnostic()?;
    Ok(line.trim().to_owned())
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .init();
    let result = parse(std::env::args().skip(1)).and_then(|o| {
        if o.image.is_some() {
            image_install(&o)
        } else {
            platform::run(&o)
        }
    });
    let code = match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    };
    // Double-clicked, the console closes with the program; leave it up long
    // enough to be read.
    if cfg!(windows) && io::stdin().is_terminal() {
        let _ = ask("\nPress Enter to close this window.");
    }
    code
}

#[cfg(not(unix))]
fn image_install(_: &options::Options) -> Result<()> {
    miette::bail!("--image is for testing on Linux");
}

#[cfg(not(windows))]
mod platform {
    use miette::{Result, bail};

    use crate::options::{Options, USAGE};

    pub fn run(_: &Options) -> Result<()> {
        bail!(
            help = USAGE,
            "this installs LosOS beside Windows; run it on Windows, or pass --image"
        );
    }
}
