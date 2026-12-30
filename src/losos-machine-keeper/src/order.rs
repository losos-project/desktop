//! The order a machine's unit starts QEMU by: what root wrote down for it
//! (prepare.rs), and the numbers its files have come under.

use std::{env, os::unix::process::CommandExt, path::Path, process::Command};

use rustix::{fs::Mode, process::umask};
use serde_json::{Value, json};

use crate::{Error, Result, arguments::Arguments};

/// What QEMU is started with.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Order {
    program: String,
    words: Vec<String>,
}

impl Order {
    /// QEMU.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Its arguments, with a file's name wherever its number goes.
    #[must_use]
    pub fn words(&self) -> &[String] {
        &self.words
    }
}

impl Order {
    /// To start `program` with `words`, a file's name wherever its number
    /// goes.
    #[must_use]
    pub fn new(program: String, words: Vec<String>) -> Order {
        Order { program, words }
    }

    /// Reads one that [`Order::text`] wrote.
    ///
    /// # Errors
    /// It is none.
    pub fn read(text: &str) -> Result<Order> {
        let broken = || Error::Definition("the order for QEMU is not readable".to_owned());
        let order: Value = serde_json::from_str(text).map_err(|_| broken())?;
        let words = order["words"].as_array().ok_or_else(broken)?;
        Ok(Order {
            program: order["program"].as_str().ok_or_else(broken)?.to_owned(),
            words: words
                .iter()
                .map(|word| word.as_str().map(str::to_owned).ok_or_else(broken))
                .collect::<Result<_>>()?,
        })
    }

    /// The order, written down.
    #[must_use]
    pub fn text(&self) -> String {
        json!({ "program": self.program, "words": self.words }).to_string()
    }

    /// The arguments, with the numbers of the files that systemd passed on:
    /// from 3 on, in the order of `names`.
    ///
    /// # Errors
    /// One of the files has not come.
    pub fn numbered(&self, names: &str) -> Result<Vec<String>> {
        let names: Vec<&str> = names.split(':').collect();
        let number = |name: &str| {
            names
                .iter()
                .position(|&come| come == name)
                .map(|index| (index + 3).to_string())
                .ok_or_else(|| Error::Conflict(format!("{name} has not come")))
        };
        self.words
            .iter()
            .map(|word| {
                // Every other piece is a file's name.
                word.split(Arguments::mark())
                    .enumerate()
                    .map(|(index, piece)| {
                        if index % 2 == 0 {
                            Ok(piece.to_owned())
                        } else {
                            number(piece)
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// Becomes the QEMU that the order in `file` describes.
    ///
    /// # Errors
    /// It could not, or it would not have returned.
    pub fn follow(file: &Path) -> Result<()> {
        let text = std::fs::read_to_string(file).map_err(Error::file(file.display()))?;
        let order = Order::read(&text)?;
        let words = order.numbered(&env::var("LISTEN_FDNAMES").unwrap_or_default())?;
        // Its sockets are in folders of their own, whose rights are what counts:
        // whoever is let into the screen's can use what is in it.
        umask(Mode::empty());
        let error = Command::new(&order.program)
            .args(words)
            .env_remove("LISTEN_PID")
            .env_remove("LISTEN_FDS")
            .env_remove("LISTEN_FDNAMES")
            .exec();
        Err(Error::File(order.program, error))
    }
}
