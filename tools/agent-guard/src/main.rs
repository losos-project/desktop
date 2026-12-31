//! `agent-guard`: checks what goes into a coding agent in CI and what comes
//! out of it (docs/ci-agents.md).

use std::process::ExitCode;

use agent_guard::{Merge, Outcome, Patch, Task};

/// The checks, by the name of their command.
struct Program;

impl Program {
    fn run(arguments: &[&str]) -> Result<Outcome, String> {
        match arguments {
            ["task", brief, name, text, limit] => Task::read(brief, name, text, limit)?.compose(),
            ["patch", repository, only @ ..] => {
                Ok(Patch::staged(repository)?.within(only).outcome())
            }
            ["merge", repository] => Ok(Merge::staged(repository)?.outcome()),
            _ => Err(
                "usage: agent-guard task <brief> <name> <text> <limit>\n       \
                      agent-guard patch <repository> [<folder>...]\n       \
                      agent-guard merge <repository>"
                    .into(),
            ),
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match Program::run(&arguments) {
        Ok(outcome) => {
            print!("{outcome}");
            outcome.code()
        }
        Err(error) => {
            eprintln!("agent-guard: {error}");
            ExitCode::FAILURE
        }
    }
}
