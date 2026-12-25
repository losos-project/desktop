//! What a launcher asks for: `flatpak run`'s arguments.

use miette::Result;

use crate::names::AppId;
use crate::tool::Reason;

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
    /// Whether it is Flatpak's help that is asked for. After the app, the
    /// same words are the app's: were they Flatpak's, it would open the app
    /// on the host.
    pub fn asks_for_help(arguments: &[String]) -> bool {
        let help = |option: &String| matches!(option.as_str(), "-h" | "--help" | "--help-all");
        arguments[..Self::options(arguments)].iter().any(help)
    }

    /// How many options come before the app. A value is always part of its
    /// option, as in `--command=sh`: Flatpak takes no other form.
    fn options(arguments: &[String]) -> usize {
        let option = |argument: &&String| argument.starts_with('-');
        arguments.iter().take_while(option).count()
    }

    /// Reads what follows `flatpak run`.
    pub fn parse(arguments: &[String]) -> Result<Self> {
        let at = Self::options(arguments);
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

    /// Whether the desktop opens the app before anyone asked for it.
    pub fn ready(&self) -> bool {
        self.options.iter().any(|o| o == "--ready")
    }

    /// The arguments for the machine's own `flatpak run`: the files are
    /// already the app's by then, so it has none to forward.
    pub fn in_machine(&self, arguments: Vec<String>) -> Vec<String> {
        let options = self
            .options
            .iter()
            .filter(|o| !matches!(o.as_str(), "--file-forwarding" | "--ready"));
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
    fn what_follows_the_app_is_the_apps() {
        let request = request("--command=sh org.gimp.GIMP//stable -c true").unwrap();
        assert_eq!(request.app.as_str(), "org.gimp.GIMP");
        assert_eq!(request.arguments, ["-c", "true"]);
        assert_eq!(request.in_machine(Vec::new())[1], "org.gimp.GIMP//stable");
    }

    #[test]
    fn readying_an_app_is_this_programs_and_not_flatpaks() {
        let request = request("--ready --command=gimp org.gimp.GIMP").unwrap();
        assert!(request.ready());
        assert_eq!(
            request.in_machine(Vec::new()),
            ["--command=gimp", "org.gimp.GIMP"]
        );
    }

    #[test]
    fn only_help_before_the_app_is_flatpaks() {
        let asks = |line: &str| {
            let arguments: Vec<String> = line.split(' ').map(str::to_owned).collect();
            Request::asks_for_help(&arguments)
        };
        assert!(asks("--help"));
        assert!(asks("--user -h org.gimp.GIMP"));
        for apps in ["--help", "-h", "--help-all", "-- --help"] {
            assert!(!asks(&format!("--command=gimp org.gimp.GIMP {apps}")));
        }
    }

    #[test]
    fn no_app_is_an_error() {
        assert!(request("--branch=stable").is_err());
        assert!(request("--command").is_err());
        assert!(request("../../etc").is_err());
    }
}
