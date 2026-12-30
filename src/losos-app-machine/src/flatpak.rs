//! `flatpak` on the host.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{ExitCode, ExitStatus};

use miette::{IntoDiagnostic, Result, bail};

use crate::direct::{Direct, Sibling};
use crate::documents::Documents;
use crate::earlier::Earlier;
use crate::machine::Machine;
use crate::own::Own;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::request::Request;
use crate::tool::{Tool, Tools};

/// What a person, the Store and every app's launcher call. `flatpak run`
/// opens the app under Flatpak's sandbox and what [`Direct`] adds, or in a
/// machine; everything else is Flatpak's own.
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

    /// `flatpak <arguments>`, as Flatpak's portal calls it for an app.
    ///
    /// # Errors
    /// When the app does not run, or its new sandbox cannot start.
    pub fn for_portal(&self, arguments: &[String]) -> Result<ExitCode> {
        let request = Request::parse(arguments.get(1..).unwrap_or_default())?;
        if let Some(own) = Own::of(&self.tools, &request) {
            return Err(own.command(&self.tools).exec()).into_diagnostic();
        }
        let person = Person::from_environment()?;
        let error = Sibling::command(&self.tools, &person, &request, arguments)?.exec();
        Err(error).into_diagnostic()
    }

    fn run(&self, arguments: &[String]) -> Result<ExitCode> {
        let request = Request::parse(arguments)?;
        if let Some(own) = Own::of(&self.tools, &request).filter(|_| !request.machine()) {
            if request.ready() {
                bail!(
                    "{} is the system's own and is not kept waiting",
                    request.app
                );
            }
            return Err(own.command(&self.tools).exec()).into_diagnostic();
        }
        let person = Person::from_environment()?;
        let earlier = Earlier::of(&person, &request.app);
        if request.ready() {
            earlier.refuse()?;
        } else {
            earlier.end_waiting();
        }
        let permissions = Permissions::of(&self.tools, &person, &request.app)?;
        let status = if request.machine() || permissions.machine() {
            self.in_machine(&person, &request, &permissions)?
        } else {
            let direct = Direct {
                tools: &self.tools,
                person: &person,
                request: &request,
                permissions: &permissions,
            };
            direct.run()?
        };
        // As a shell reports it: a program's own status, or 128 and the
        // signal that ended it.
        let code = status.code().or(status.signal().map(|s| 128 + s));
        Ok(code
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from))
    }

    fn in_machine(
        &self,
        person: &Person,
        request: &Request,
        permissions: &Permissions,
    ) -> Result<ExitStatus> {
        let documents = Documents {
            tools: &self.tools,
            app: &request.app,
        };
        documents.start(person);
        let arguments = if request.forwards_files() {
            documents.forward(&request.arguments)?
        } else {
            request.arguments.clone()
        };
        let machine = Machine {
            tools: &self.tools,
            person,
            app: &request.app,
            permissions,
            ready: request.ready(),
        };
        machine.run(&request.in_machine(arguments))
    }
}
