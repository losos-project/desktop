//! What this boot does about the hardware: the matched rules, and the
//! files under /run that carry them out.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rule::Rule;

/// A rule that matched, with what it matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matched {
    pub rule: String,
    pub devices: Vec<String>,
    pub load: Vec<String>,
    pub blacklist: Vec<String>,
    pub fallback: Vec<String>,
    pub flags: Vec<String>,
}

/// What this boot does about the machine's hardware.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub matched: Vec<Matched>,
    /// Modules reserved by rules that did not match.
    #[serde(default)]
    pub reserved: Vec<String>,
}

impl Plan {
    /// Matches every rule against the report.
    ///
    /// A report that could not be read is `Value::Null`, which matches
    /// nothing, so the plan still reserves what it reserves: without facter,
    /// a machine boots on the drivers it would have had with no rules.
    #[must_use]
    pub fn new(rules: &[Rule], report: &Value) -> Self {
        let mut plan = Self::default();
        for rule in rules {
            match rule.matches(report) {
                Some(devices) => plan.matched.push(Matched {
                    rule: rule.name.clone(),
                    devices,
                    load: rule.load.clone(),
                    blacklist: rule.blacklist.clone(),
                    fallback: rule.fallback.clone(),
                    flags: rule.flags.clone(),
                }),
                None => plan.reserved.extend(rule.reserve.iter().cloned()),
            }
        }
        plan
    }

    /// The modprobe.d file: a blacklist line per displaced or reserved
    /// module.
    #[must_use]
    pub fn modprobe_conf(&self) -> String {
        let mut text = String::from(HEADER);
        let displaced = self.matched.iter().flat_map(|m| &m.blacklist);
        for module in displaced.chain(&self.reserved) {
            text.push_str("blacklist ");
            text.push_str(module);
            text.push('\n');
        }
        text
    }

    /// The modules-load.d file: a line per module to load.
    #[must_use]
    pub fn modules_load(&self) -> String {
        let mut text = String::from(HEADER);
        for m in &self.matched {
            for module in &m.load {
                text.push_str(module);
                text.push('\n');
            }
        }
        text
    }

    /// Every flag a matched rule sets, once each.
    #[must_use]
    pub fn flags(&self) -> BTreeSet<&str> {
        self.matched
            .iter()
            .flat_map(|m| m.flags.iter().map(String::as_str))
            .collect()
    }

    /// Writes the plan under `out`, which is /run on a running system.
    ///
    /// # Errors
    /// If the old flags cannot be removed, or a file cannot be written.
    pub fn write(&self, out: &Path) -> io::Result<()> {
        // Every file is written even when nothing matched, and the flags are
        // replaced rather than added to, so running it twice in one boot
        // leaves what the second run decided.
        let dir = out.join("losos/hardware");
        let flags = dir.join("flags");
        match fs::remove_dir_all(&flags) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        fs::create_dir_all(&flags)?;
        for flag in self.flags() {
            fs::write(flags.join(flag), "")?;
        }
        fs::write(dir.join("plan.json"), serde_json::to_vec_pretty(self)?)?;
        write(
            out.join("modprobe.d/losos-hardware.conf"),
            &self.modprobe_conf(),
        )?;
        write(
            out.join("modules-load.d/losos-hardware.conf"),
            &self.modules_load(),
        )
    }

    /// Reads back what `write` left under `out`.
    ///
    /// # Errors
    /// If the plan is not there or is not one.
    pub fn read(out: &Path) -> io::Result<Self> {
        Ok(serde_json::from_slice(&fs::read(
            out.join("losos/hardware/plan.json"),
        )?)?)
    }

    /// The matched rules one of whose modules is not loaded, by
    /// /sys/module (`sys_module`), where the kernel lists a module under its
    /// name with dashes made underscores.
    pub fn failed<'a>(&'a self, sys_module: &'a Path) -> impl Iterator<Item = &'a Matched> + 'a {
        self.matched.iter().filter(move |m| {
            m.load
                .iter()
                .any(|module| !sys_module.join(module.replace('-', "_")).exists())
        })
    }
}

const HEADER: &str =
    "# Written at boot by losos-hardware from this machine's nixos-facter report.\n";

fn write(path: PathBuf, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)
}
