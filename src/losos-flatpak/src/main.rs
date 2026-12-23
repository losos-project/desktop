//! `flatpak` on the host: the Flatpak machine's own, run there.

use std::process::ExitCode;

use losos_flatpak::{Agent, Files, Helper, Host, Terminal, Token, Visit};
use miette::{IntoDiagnostic, miette};

/// The command as the person typed it.
struct Flatpak {
    args: Vec<String>,
}

impl Flatpak {
    fn from_command_line() -> miette::Result<Flatpak> {
        std::env::args_os()
            .skip(1)
            .map(|arg| {
                arg.into_string()
                    .map_err(|arg| miette!("{} is not UTF-8", arg.display()))
            })
            .collect::<Result<_, _>>()
            .map(|args| Flatpak { args })
    }

    fn run(self) -> miette::Result<u8> {
        let token = Token::new().into_diagnostic()?;
        let files = Files::pick(self.args, &token);
        let helper = Helper::read()?;
        let agent = Agent::find()?;
        agent.start()?;
        helper.install(&agent, &token)?;
        let link = Visit {
            agent: &agent,
            helper: &helper,
            token: &token,
        }
        .connect()?;
        Host::new(link)
            .into_diagnostic()?
            .run(&files, Terminal::here().as_ref())
    }
}

fn main() -> ExitCode {
    match Flatpak::from_command_line().and_then(Flatpak::run) {
        Ok(status) => ExitCode::from(status),
        Err(error) => {
            eprintln!("flatpak: {error}");
            for cause in error.chain().skip(1) {
                eprintln!("  {cause}");
            }
            ExitCode::FAILURE
        }
    }
}
