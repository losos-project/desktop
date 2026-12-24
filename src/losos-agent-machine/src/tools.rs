//! The tools channel's end in the person's session: it sorts what their
//! machine asks and answers it.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use miette::{IntoDiagnostic, Result, WrapErr};
use serde_json::Value;
use tracing::{info, warn};

use losos_agent_machine::{classify, reply, Call};

use crate::{listen, read_line, runtime_dir};

/// The person's end, in their session.
pub struct Session {
    runtime: PathBuf,
}

impl Session {
    pub fn from_environment() -> Result<Self> {
        runtime_dir().map(|runtime| Self { runtime })
    }

    fn socket(&self) -> PathBuf {
        self.runtime.join("losos-agent-tools.sock")
    }

    /// Hands one request to the session, and waits for its answer.
    pub fn ask(&self, line: &str) -> Result<String> {
        let mut session = UnixStream::connect(self.socket())
            .into_diagnostic()
            .wrap_err("the desktop is not answering its tools channel")?;
        writeln!(session, "{line}").into_diagnostic()?;
        read_line(&mut session)
    }

    /// Answers the machine for as long as the session runs. Each connection
    /// is one request, as on derisk's socket.
    pub fn serve(&self) -> Result<()> {
        let listener = listen(&self.socket())?;
        info!("serving the Agent's machine its tools");
        std::thread::scope(|scope| {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        scope.spawn(move || {
                            if let Err(e) = self.answer(stream) {
                                warn!("{e:?}");
                            }
                        });
                    }
                    Err(e) => warn!(error = %e, "cannot accept"),
                }
            }
        });
        Ok(())
    }

    fn answer(&self, mut machine: UnixStream) -> Result<()> {
        machine
            .set_read_timeout(Some(Duration::from_secs(30)))
            .into_diagnostic()?;
        let answer = match classify(&read_line(&mut machine)?) {
            Call::Desktop(request) => self
                .desktop(&request)
                .unwrap_or_else(|error| reply(Err(error.to_string()))),
            Call::OpenUri(uri) => {
                info!(uri, "opening a link from the Agent's machine");
                let opened = Command::new("xdg-open")
                    .arg(&uri)
                    .stdin(Stdio::null())
                    .spawn()
                    .map(drop)
                    .map_err(|e| format!("could not run xdg-open: {e}"));
                reply(opened.map(|()| Value::Null))
            }
            Call::Theme => {
                info!("the Agent's machine read the desktop's theme");
                reply(self.theme())
            }
            Call::Refused(why) => {
                info!(why, "refused a request from the Agent's machine");
                reply(Err(why))
            }
        };
        writeln!(machine, "{answer}").into_diagnostic()
    }

    /// Every request the machine makes of the desktop is in the person's
    /// journal, as a refused one is.
    fn desktop(&self, request: &str) -> Result<String> {
        let parsed: Value = serde_json::from_str(request).into_diagnostic()?;
        info!(
            method = parsed["method"].as_str(),
            "the Agent's machine used the desktop"
        );
        let socket = self.runtime.join("derisk/agent.sock");
        let mut desktop = UnixStream::connect(&socket)
            .into_diagnostic()
            .wrap_err_with(|| format!("no derisk session on {}", socket.display()))?;
        writeln!(desktop, "{request}").into_diagnostic()?;
        read_line(&mut desktop)
    }

    fn theme(&self) -> Result<Value, String> {
        let theme = std::fs::read(self.runtime.join("derisk/theme.json"));
        theme
            .map_err(|e| e.to_string())
            .and_then(|theme| serde_json::from_slice(&theme).map_err(|e| e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    /// A session answering in a folder of its own.
    fn session(name: &str) -> Session {
        let runtime = std::env::temp_dir().join(format!("losos-{name}-{}", std::process::id()));
        std::fs::create_dir_all(runtime.join("derisk")).unwrap();
        std::fs::write(runtime.join("derisk/theme.json"), r##"{"accent":"#fff"}"##).unwrap();
        let _ = std::fs::remove_file(runtime.join("losos-agent-tools.sock"));
        Session { runtime }
    }

    #[test]
    fn a_request_reaches_the_session_and_its_answer_comes_back() {
        let ours = session("agent-tools");
        let served = Session {
            runtime: ours.runtime.clone(),
        };
        std::thread::spawn(move || served.serve());
        while !ours.socket().exists() {
            std::thread::yield_now();
        }
        let theme = loop {
            // The socket is there a moment before it takes connections.
            if let Ok(answer) = ours.ask(r#"{"method":"theme"}"#) {
                break answer;
            }
        };
        assert_eq!(theme, r##"{"ok":true,"result":{"accent":"#fff"}}"##);
        let mode = std::fs::metadata(ours.socket()).unwrap().mode();
        assert_eq!(mode & 0o177, 0, "others may connect: {mode:o}");
        let refused = ours.ask(r#"{"method":"register_menu"}"#).unwrap();
        assert!(refused.contains("not for the Agent's machine"), "{refused}");
        std::fs::remove_dir_all(&ours.runtime).unwrap();
    }

    #[test]
    fn with_nobody_serving_the_machine_hears_why() {
        let gone = session("agent-tools-gone");
        let error = gone.ask(r#"{"method":"theme"}"#).unwrap_err();
        assert!(error.to_string().contains("not answering"), "{error}");
        std::fs::remove_dir_all(&gone.runtime).unwrap();
    }
}
