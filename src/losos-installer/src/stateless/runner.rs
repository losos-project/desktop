//! How an install of LosOS's layout runs its commands: each with the
//! medium's PATH, its output forwarded line by line to the page, and the
//! page told which stage the install is in.
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

use losos_install_core::{Activity, Error, Note, Runner};

use crate::stateless::plan::Extra;
pub use crate::stateless::stages::Stage;

/// What the runner tells the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Stage(Stage),
    Line(String),
}

/// The runner.
#[derive(Debug, Clone)]
pub struct Console {
    /// Where the page's events go.
    pub events: Sender<Said>,
    /// The medium's PATH, put first.
    pub path: String,
}

impl Console {
    fn say(&self, line: impl Into<String>) {
        let _ = self.events.send(Said::Line(line.into()));
    }

    /// Run `argv` with stdin from `input`, forwarding its output.
    fn exec(&self, argv: &[String], input: Option<&Path>) -> Result<(), Error> {
        let line = argv.join(" ");
        self.say(format!("$ {line}"));
        let fail = |why: String| Error::Command(line.clone(), why);
        let (program, rest) = argv
            .split_first()
            .ok_or_else(|| fail("empty command".into()))?;
        let stdin = match input {
            Some(p) => Stdio::from(fs::File::open(p).map_err(|e| fail(e.to_string()))?),
            None => Stdio::null(),
        };
        let path = format!(
            "{}:{}",
            self.path,
            std::env::var("PATH").unwrap_or_default()
        );
        let mut child = Command::new(program)
            .args(rest)
            .env("PATH", path)
            .env("SYSTEMD_COLORS", "0")
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| fail(e.to_string()))?;
        let forward = |stream: Box<dyn Read + Send>| {
            let events = self.events.clone();
            thread::spawn(move || {
                for l in BufReader::new(stream).lines().map_while(Result::ok) {
                    let _ = events.send(Said::Line(l));
                }
            })
        };
        let out = child.stdout.take().map(|s| forward(Box::new(s)));
        let err = child.stderr.take().map(|s| forward(Box::new(s)));
        let status = child.wait().map_err(|e| fail(e.to_string()))?;
        out.into_iter().chain(err).for_each(|t| drop(t.join()));
        if status.success() {
            Ok(())
        } else {
            Err(fail(status.to_string()))
        }
    }

    /// The disko scripts' fixed drive names, made links to `drives`.
    fn link(dir: &Path, drives: &[PathBuf]) -> Result<(), Error> {
        let io = |what: String| move |e| Error::Io(what, e);
        if dir.exists() {
            fs::remove_dir_all(dir).map_err(io(format!("removing {}", dir.display())))?;
        }
        fs::create_dir_all(dir).map_err(io(format!("making {}", dir.display())))?;
        for (i, drive) in drives.iter().enumerate() {
            let link = dir.join(format!("drive{i}"));
            std::os::unix::fs::symlink(drive, &link)
                .map_err(io(format!("linking {}", link.display())))?;
        }
        Ok(())
    }
}

impl Runner for Console {
    type Extra = Extra;

    fn run(&mut self, argv: &[String], activity: Activity) -> Result<(), Error> {
        let _ = self.events.send(Said::Stage(Stage::of(activity)));
        self.exec(argv, None)?;
        // The flake comes from the read-only store, and install-target.nix
        // is written into the copy next.
        if activity == Activity::Fetch
            && let Some(work) = argv.last()
        {
            let chmod = ["chmod", "-R", "u+w", work.as_str()].map(String::from);
            self.exec(&chmod, None)?;
        }
        Ok(())
    }

    fn note(&mut self, note: &Note) {
        self.say(note.to_string());
    }

    fn custom(&mut self, step: &Extra) -> Result<(), Error> {
        match step {
            Extra::LoadStore(registration) => {
                let argv = ["nix-store", "--load-db"].map(String::from);
                self.exec(&argv, Some(registration))
            }
            Extra::LinkDrives(dir, drives) => Console::link(dir, drives),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn runs_with_the_path_and_forwards_output() {
        let (tx, rx) = mpsc::channel();
        let mut console = Console {
            events: tx,
            path: "/nonexistent".into(),
        };
        let argv = ["sh", "-c", "echo $PATH; echo oops >&2"].map(String::from);
        console.run(&argv, Activity::Format).unwrap();
        drop(console);
        let said: Vec<Said> = rx.iter().collect();
        assert_eq!(said[0], Said::Stage(Stage::Format));
        assert!(
            said.iter()
                .any(|s| matches!(s, Said::Line(l) if l.starts_with("/nonexistent:")))
        );
        assert!(said.contains(&Said::Line("oops".into())));
    }

    #[test]
    fn a_failure_names_the_command() {
        let (tx, _rx) = mpsc::channel();
        let mut console = Console {
            events: tx,
            path: String::new(),
        };
        let e = console
            .run(&["false".to_owned()], Activity::Install)
            .unwrap_err();
        assert!(e.to_string().starts_with("false failed"));
    }

    #[test]
    fn links_drives_in_order() {
        let dir = std::env::temp_dir().join(format!("losos-links-{}", std::process::id()));
        let drives = [PathBuf::from("/dev/a"), PathBuf::from("/dev/b")];
        Console::link(&dir, &drives).unwrap();
        Console::link(&dir, &drives[..1]).unwrap();
        assert_eq!(fs::read_link(dir.join("drive0")).unwrap(), drives[0]);
        assert!(!dir.join("drive1").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
