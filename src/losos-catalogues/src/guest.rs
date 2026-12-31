//! Handing something to a guest: a file it opens or installs, or a page of
//! its own store.

use std::{fs, path::PathBuf};

use serde::Deserialize;

use crate::{
    error::Error,
    source::{Platform, Source},
    tool::Tool,
};

pub struct Guest(Platform);

/// What a guest's `status` prints, as far as it matters here.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Status {
    state: String,
    system: String,
}

impl Guest {
    pub fn of(platform: Platform) -> Self {
        Self(platform)
    }

    /// Starts it, unless nobody has set it up.
    pub fn ready(&self) -> Result<(), Error> {
        let status = self.status()?;
        match status.state.as_str() {
            "running" => {}
            "off" | "starting" => self.tell(&["start".into()])?,
            _ => return Err(Error::NotSetUp(self.0)),
        }
        if status.system == "puredarwin" {
            return Err(Error::PureDarwin);
        }
        Ok(())
    }

    fn status(&self) -> Result<Status, Error> {
        // A platform whose support is not in this version of LosOS.
        let output = Tool::named(self.0.command())
            .output(&["status"])
            .map_err(|_| Error::NotSetUp(self.0))?;
        serde_json::from_slice(&output).map_err(|e| Error::Tool(self.0.command(), e.to_string()))
    }

    /// Android installs the files as one app; Windows and macOS open the
    /// file, as a double click there would.
    pub fn take(&self, files: &[PathBuf]) -> Result<(), Error> {
        let verb = match self.0 {
            Platform::Windows | Platform::Macos => "send",
            _ => "install",
        };
        let mut args = vec![verb.to_owned()];
        if files.len() > 1 {
            args.push("--together".to_owned());
        }
        args.extend(files.iter().map(|file| file.to_string_lossy().into_owned()));
        self.tell(&args)
    }

    /// Opens an app's page in the store the guest came with.
    pub fn page(&self, source: Source, id: &str) -> Result<(), Error> {
        let address = match source {
            Source::Play => format!("market://details?id={id}"),
            Source::MacStore => format!("macappstore://apps.apple.com/app/id{id}"),
            Source::IphoneStore | Source::IpadStore => {
                format!("itms-apps://apps.apple.com/app/id{id}")
            }
            _ => return Err(Error::Unsupported(source.title())),
        };
        self.ready()?;
        if self.0 != Platform::Macos {
            self.tell(&["open-url".to_owned(), address])?;
            return match self.0 {
                // Which run with their window closed, and don't open it.
                Platform::Ios | Platform::Ipados => {
                    Tool::named(self.0.command()).leave(&["screen"])
                }
                _ => Ok(()),
            };
        }
        // macOS's app server opens files, and this is an address in one.
        let folder =
            std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let file = folder.join(format!("app-{id}.inetloc"));
        fs::write(&file, Self::location(&address)).map_err(|e| Error::File(file.clone(), e))?;
        let taken = self.take(std::slice::from_ref(&file));
        let _ = fs::remove_file(&file);
        taken
    }

    pub fn location(address: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict><key>URL</key>\
             <string>{address}</string></dict></plist>\n"
        )
    }

    fn tell(&self, args: &[String]) -> Result<(), Error> {
        let ran = Tool::named(self.0.command()).run(args)?;
        if ran.ok() {
            return Ok(());
        }
        Err(Error::Guest(self.0, Self::reason(ran.errors()).to_owned()))
    }

    /// Why, out of what adb or another printed. They end with the line that
    /// says it, in which adb has the file's path before Android's answer.
    pub fn reason(errors: &str) -> &str {
        let last = errors.lines().last().unwrap_or("it did not say why");
        last.split_once(": Failure [")
            .and_then(|(_, answer)| answer.strip_suffix(']'))
            .unwrap_or(last)
    }
}
