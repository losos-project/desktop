//! Which laptop this is, as hostnamed knows it.

use std::{fmt, process::Command};

use serde::Deserialize;

use crate::error::Error;

/// A laptop's maker and model, which is all that leaves the computer.
#[derive(Debug, Deserialize)]
pub struct Laptop {
    #[serde(rename = "HardwareVendor")]
    maker: Option<String>,
    #[serde(rename = "HardwareModel")]
    model: Option<String>,
    #[serde(rename = "Chassis")]
    chassis: Option<String>,
}

impl Laptop {
    /// This computer, if it is a laptop that says its model.
    pub fn here() -> Result<Option<Self>, Error> {
        let failed = |why| Error::Tool("hostnamectl", why);
        let output = Command::new("hostnamectl")
            .arg("--json=short")
            .output()
            .map_err(|error| failed(error.to_string()))?;
        if !output.status.success() {
            return Err(failed(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        Self::read(&output.stdout).map_err(|error| failed(error.to_string()))
    }

    /// A laptop from what `hostnamectl` says. A virtual machine, a desktop
    /// computer and a tablet are none.
    pub fn read(said: &[u8]) -> Result<Option<Self>, serde_json::Error> {
        let computer: Self = serde_json::from_slice(said)?;
        let folds = matches!(computer.chassis.as_deref(), Some("laptop" | "convertible"));
        Ok(Some(computer).filter(|computer| folds && computer.words().next().is_some()))
    }

    /// The words of its model, in small letters.
    pub fn words(&self) -> impl Iterator<Item = String> {
        Self::split(self.model.as_deref().unwrap_or_default())
    }

    /// The words of a text, in small letters.
    pub fn split(text: &str) -> impl Iterator<Item = String> {
        text.split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
    }
}

impl fmt::Display for Laptop {
    /// The maker once, also where the model begins with it.
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let model = self.model.as_deref().unwrap_or_default();
        let maker = self.maker.as_deref().unwrap_or_default();
        let named = Self::split(maker).all(|word| self.words().any(|other| other == word));
        if named {
            write!(out, "{model}")
        } else {
            write!(out, "{maker} {model}")
        }
    }
}
