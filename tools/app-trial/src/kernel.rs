//! What the kernel says about a program that crashes: at which address and in
//! which library.

use std::process::Command;

use crate::kit::Kit;

/// The end of the kernel's log at one moment.
pub struct Kernel(Option<String>);

impl Kernel {
    pub fn now(kit: &Kit) -> Self {
        Self(Self::log(kit).lines().last().map(str::to_owned))
    }

    /// The crashes since then. Apps are opened side by side, so one of them
    /// may be another app's. Its line begins with the program's name.
    pub fn crashes_since(&self, kit: &Kit) -> Vec<String> {
        self.crashes_in(&Self::log(kit))
    }

    /// Nothing where the log can't be read, as the trial goes on without it.
    fn log(kit: &Kit) -> String {
        let out = Command::new(kit.program("dmesg")).output();
        out.map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default()
    }

    /// Without a clock, as the kernel's and the system's may differ.
    fn crashes_in(&self, log: &str) -> Vec<String> {
        let last = self.0.as_deref();
        let new: Vec<&str> = log
            .lines()
            .rev()
            .take_while(|line| Some(*line) != last)
            .collect();
        let words = [": segfault at ", "general protection fault", " trap "];
        new.into_iter()
            .rev()
            .filter(|line| words.iter().any(|word| line.contains(word)))
            .map(|line| {
                let line = line.split_once("] ").map_or(line, |(_, text)| text);
                format!("The kernel: {}", line.trim())
                    .chars()
                    .take(300)
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
