//! `flatpak` on the host.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::ExitCode;

use miette::{IntoDiagnostic, Result};

use crate::documents::Documents;
use crate::earlier::Earlier;
use crate::machine::Machine;
use crate::person::Person;
use crate::request::Request;
use crate::tool::{Tool, Tools};

/// What a person, the Store and every app's launcher call. `flatpak run`
/// opens the app in a machine; everything else is Flatpak's own.
#[derive(Debug)]
pub struct Flatpak {
    tools: Tools,
}

impl Flatpak {
    /// # Errors
    /// Without the folder of tools the package sets.
    pub fn from_environment() -> Result<Self> {
        Ok(Self {
            tools: Tools::from_environment()?,
        })
    }

    /// `flatpak <arguments>`.
    ///
    /// # Errors
    /// When the app cannot be run, or its machine cannot be made.
    pub fn main(&self, arguments: &[String]) -> Result<ExitCode> {
        // Global options may come before the command, as `flatpak -v run`.
        let command = arguments.iter().position(|a| !a.starts_with('-'));
        match command {
            Some(at) if arguments[at] == "run" && !Request::asks_for_help(&arguments[at + 1..]) => {
                self.run(&arguments[at + 1..])
            }
            _ => {
                let error = self.tools.command(Tool::Flatpak).args(arguments).exec();
                Err(error).into_diagnostic()
            }
        }
    }

    fn run(&self, arguments: &[String]) -> Result<ExitCode> {
        let request = Request::parse(arguments)?;
        let person = Person::from_environment()?;
        let earlier = Earlier::of(&person, &request.app);
        if request.ready() {
            earlier.refuse()?;
        } else {
            earlier.end_waiting();
        }
        let documents = Documents {
            tools: &self.tools,
            app: &request.app,
        };
        documents.start(&person);
        let arguments = if request.forwards_files() {
            documents.forward(&request.arguments)?
        } else {
            request.arguments.clone()
        };
        let machine = Machine {
            tools: &self.tools,
            person: &person,
            app: &request.app,
            ready: request.ready(),
        };
        let status = machine.run(&request.in_machine(arguments))?;
        // As a shell reports it: a program's own status, or 128 and the
        // signal that ended it.
        let code = status.code().or(status.signal().map(|s| 128 + s));
        Ok(code
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from))
    }
}
