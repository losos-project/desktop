//! Running a console program with no console window: the setup's batch file
//! and the scripts of its scheduled tasks (docs/windows-apps.md).

use std::process::{Command, ExitCode};

/// A console program and its arguments, to be run without a window.
#[derive(Debug)]
pub struct Quiet(Command);

impl Quiet {
    /// The program that `line` names first, with the rest as its arguments.
    /// None when the line is empty.
    #[must_use]
    pub fn new(line: &[String]) -> Option<Self> {
        let (program, args) = line.split_first()?;
        let mut command = Command::new(program);
        command.args(args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        Some(Self(command))
    }

    /// Runs it to its end, so the task that asked for it knows how it went.
    pub fn run(mut self) -> ExitCode {
        match self.0.status() {
            Ok(status) => status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .map_or(ExitCode::FAILURE, ExitCode::from),
            Err(e) => {
                eprintln!("{}: {e}", self.0.get_program().to_string_lossy());
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_line_names_no_program() {
        assert!(Quiet::new(&[]).is_none());
    }

    /// PowerShell exits with 7 when its console has no window, else with 1.
    #[cfg(windows)]
    #[test]
    fn a_console_program_gets_no_window() {
        let script = "$k = Add-Type -PassThru -Name K -MemberDefinition \
            '[DllImport(\"kernel32.dll\")] public static extern IntPtr GetConsoleWindow();'; \
            if ($k::GetConsoleWindow() -eq [IntPtr]::Zero) { exit 7 } else { exit 1 }";
        let line = ["powershell.exe", "-NoProfile", "-Command", script].map(String::from);
        let status = Quiet::new(&line)
            .expect("the line has a program")
            .0
            .status()
            .expect("PowerShell runs");
        assert_eq!(status.code(), Some(7));
    }
}
