//! The steps of a script: each line, and what it does. Those that act on a
//! window have modules of their own.

use std::path::Path;
use std::time::Duration;

use app_windows_protocol::{Clipboard, Launch, Message};

use super::arguments::{expand, number, trailing_seconds};
use super::Run;
use crate::files;

mod menus;
mod pictures;
mod pointer;
mod typing;
mod windows;

impl Run {
    pub(super) fn step(&mut self, line: &str) -> Result<(), String> {
        if let Some(why) = &self.world.lost {
            return Err(format!("the connection is gone: {why}"));
        }
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let args: Vec<&str> = rest.split_whitespace().collect();
        match verb {
            "launch" => {
                self.launch(rest);
                Ok(())
            }
            "window" => self.choose(&args),
            "keys" => self.type_keys(rest),
            "text" => self.type_text(rest),
            "key" => self.press(rest),
            "hold" => self.hold(&args),
            "expect-rate" => self.expect_rate(&args),
            "click" | "drag" | "scroll" => self.point(verb, &args),
            "shot" => self.shot(&args),
            "shot-popup" => self.shot_popup(&args),
            "expect-change" => self.expect_change(&args),
            "resize" => self.resize(&args),
            "expect-size" => self.expect_size(&args),
            "expect-title" => self.expect_title(rest),
            "expect-menus" => self.expect_menus(rest),
            "menu" => self.pick(rest),
            "clipboard" => {
                self.set_clipboard(rest);
                Ok(())
            }
            "expect-clipboard" => self.expect_clipboard(rest),
            "latency" => self.time_keys(&args),
            "close" => self.close(),
            "expect-closed" => self.expect_closed(&args),
            "run" => Self::command(rest),
            "send" => self.send(rest),
            "wait" => self.wait(&args),
            other => Err(format!("unknown step {other}")),
        }
    }

    fn launch(&self, rest: &str) {
        self.link.send(Message::Launch(Launch {
            id: rest.trim().to_owned(),
            windows: None,
        }));
    }

    fn set_clipboard(&self, rest: &str) {
        self.link.send(Message::Clipboard(Clipboard {
            text: rest.to_owned(),
        }));
    }

    fn expect_clipboard(&mut self, rest: &str) -> Result<(), String> {
        let (text, wait) = trailing_seconds(rest);
        if !self.pump(wait, |w| w.clipboard.as_deref() == Some(text.as_str())) {
            // Not what it holds: that is the guest's person's.
            return Err(format!(
                "the guest's clipboard is not what was expected ({})",
                if self.world.clipboard.is_some() {
                    "it has something else"
                } else {
                    "nothing came"
                }
            ));
        }
        Ok(())
    }

    fn command(rest: &str) -> Result<(), String> {
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(rest)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(())
    }

    fn send(&mut self, rest: &str) -> Result<(), String> {
        let (path, within) = trailing_seconds(rest);
        let path = expand(&path);
        self.files_sent += 1;
        let file = self.files_sent;
        let errors = self.world.errors.len();
        files::send_one(&self.link, file, Path::new(&path), true)?;
        if !self.pump(within, |w| {
            w.saved.contains_key(&file) || w.errors.len() > errors
        }) {
            return Err(format!("{path} was not saved"));
        }
        if let Some(e) = self.world.errors.get(errors) {
            return Err(e.clone());
        }
        eprintln!("          saved as {}", self.world.saved[&file]);
        Ok(())
    }

    fn wait(&mut self, args: &[&str]) -> Result<(), String> {
        let length = Duration::from_millis(number(args.first().copied())?);
        self.pump(length, |_| false);
        Ok(())
    }
}
