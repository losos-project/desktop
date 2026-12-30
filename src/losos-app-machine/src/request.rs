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
        let request = Self {
            options: arguments[..at].to_vec(),
            app: AppId::parse(id)?,
            named: app.clone(),
            arguments: arguments[at + 1..].to_vec(),
        };
        Ok(request.without_the_bus())
    }

    /// Some of GNOME's launchers only have the bus start the app, outside of
    /// what they were started in. This starts the app itself.
    fn without_the_bus(mut self) -> Self {
        let bus = |option: &String| option == "--command=gapplication";
        if self.options.iter().any(bus)
            && self
                .arguments
                .starts_with(&["launch".into(), self.app.as_str().into()])
        {
            self.options.retain(|option| !bus(option));
            self.arguments.drain(..2);
        }
        self
    }

    pub fn has(&self, option: &str) -> bool {
        self.options.iter().any(|o| o == option)
    }

    /// Whether the app is to have a machine of its own this time.
    pub fn machine(&self) -> bool {
        self.has("--machine")
    }

    /// Whether the arguments name files between `@@` marks, which the app
    /// is to be given through the document portal.
    pub fn forwards_files(&self) -> bool {
        self.has("--file-forwarding")
    }

    /// Whether the desktop opens the app before anyone asked for it.
    pub fn ready(&self) -> bool {
        self.has("--ready")
    }

    /// The arguments for the machine's own `flatpak run`: the files are
    /// already the app's by then, so it has none to forward.
    pub fn in_machine(&self, arguments: Vec<String>) -> Vec<String> {
        let mut all = self.theirs();
        all.retain(|option| option != "--file-forwarding");
        all.push(self.named.clone());
        all.extend(arguments);
        all
    }

    /// The arguments for `flatpak run` itself, which forwards files.
    pub fn for_flatpak(&self) -> Vec<String> {
        let mut all = self.theirs();
        all.push(self.named.clone());
        all.extend(self.arguments.iter().cloned());
        all
    }

    /// The options that are Flatpak's and not this program's.
    fn theirs(&self) -> Vec<String> {
        let ours = |option: &&String| matches!(option.as_str(), "--ready" | "--machine");
        let theirs = self.options.iter().filter(|option| !ours(option));
        theirs.cloned().collect()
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
    fn an_app_is_started_and_not_asked_for_on_the_bus() {
        let line = "--arch=x86_64 --command=gapplication --file-forwarding org.gnome.Weather launch org.gnome.Weather @@u @@";
        let theirs = request(line).unwrap().for_flatpak();
        assert_eq!(
            theirs.join(" "),
            "--arch=x86_64 --file-forwarding org.gnome.Weather @@u @@"
        );
        let other = "--command=gapplication org.gnome.Weather action org.gnome.Weather quit";
        assert_eq!(request(other).unwrap().for_flatpak().join(" "), other);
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
        let request = request("--ready --machine --command=gimp org.gimp.GIMP").unwrap();
        assert!(request.ready() && request.machine());
        assert_eq!(
            request.in_machine(Vec::new()),
            ["--command=gimp", "org.gimp.GIMP"]
        );
        assert_eq!(request.for_flatpak(), request.in_machine(Vec::new()));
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
