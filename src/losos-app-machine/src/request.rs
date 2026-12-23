//! What a launcher asks for: `flatpak run`'s arguments.

use miette::Result;

use crate::names::AppId;
use crate::tool::Reason;

/// Options of `flatpak run` whose value may be an argument of its own.
#[derive(Clone, Copy)]
enum Valued {
    Arch,
    Branch,
    Command,
    Cwd,
}

impl Valued {
    const fn all() -> [Self; 4] {
        [Self::Arch, Self::Branch, Self::Command, Self::Cwd]
    }

    const fn option(self) -> &'static str {
        match self {
            Self::Arch => "--arch",
            Self::Branch => "--branch",
            Self::Command => "--command",
            Self::Cwd => "--cwd",
        }
    }
}

/// `flatpak run <options> <app> <arguments>`.
#[derive(Debug, PartialEq)]
pub struct Request {
    pub options: Vec<String>,
    pub app: AppId,
    /// The app as it was named, with its branch if that was given.
    pub named: String,
    pub arguments: Vec<String>,
}

impl Request {
    /// Reads what follows `flatpak run`.
    pub fn parse(arguments: &[String]) -> Result<Self> {
        let mut at = 0;
        while let Some(argument) = arguments.get(at) {
            if !argument.starts_with('-') {
                break;
            }
            let valued = Valued::all().iter().any(|v| v.option() == argument);
            at += if valued { 2 } else { 1 };
        }
        let app = arguments
            .get(at)
            .into_diagnostic_or("flatpak run: no app is named")?;
        // `app//branch` and `app/<id>/<arch>/<branch>` name one too.
        let id = app.strip_prefix("app/").unwrap_or(app);
        let id = id.split('/').next().unwrap_or(id);
        Ok(Self {
            options: arguments[..at].to_vec(),
            app: AppId::parse(id)?,
            named: app.clone(),
            arguments: arguments[at + 1..].to_vec(),
        })
    }

    /// Whether the arguments name files between `@@` marks, which the app
    /// is to be given through the document portal.
    pub fn forwards_files(&self) -> bool {
        self.options.iter().any(|o| o == "--file-forwarding")
    }

    /// The arguments for the machine's own `flatpak run`: the files are
    /// already the app's by then, so it has none to forward.
    pub fn in_machine(&self, arguments: Vec<String>) -> Vec<String> {
        let options = self.options.iter().filter(|o| *o != "--file-forwarding");
        options
            .cloned()
            .chain([self.named.clone()])
            .chain(arguments)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(line: &str) -> Result<Request> {
        let arguments: Vec<String> = line.split(' ').map(str::to_owned).collect();
        Request::parse(&arguments)
    }

    #[test]
    fn reads_what_flatpak_writes_into_launchers() {
        let line = "--branch=stable --arch=x86_64 --command=gimp --file-forwarding org.gimp.GIMP @@u file:///a @@";
        let request = request(line).unwrap();
        assert_eq!(request.app.as_str(), "org.gimp.GIMP");
        assert!(request.forwards_files());
        let inside = request.in_machine(vec!["file:///b".into()]);
        assert_eq!(
            inside.join(" "),
            "--branch=stable --arch=x86_64 --command=gimp org.gimp.GIMP file:///b"
        );
    }

    #[test]
    fn a_value_is_not_the_app() {
        let request = request("--command sh org.gimp.GIMP//stable -c true").unwrap();
        assert_eq!(request.app.as_str(), "org.gimp.GIMP");
        assert_eq!(request.arguments, ["-c", "true"]);
        assert_eq!(request.in_machine(Vec::new())[2], "org.gimp.GIMP//stable");
    }

    #[test]
    fn no_app_is_an_error() {
        assert!(request("--branch=stable").is_err());
        assert!(request("--command").is_err());
        assert!(request("../../etc").is_err());
    }
}
