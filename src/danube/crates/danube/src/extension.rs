//! `danube install-extension FILE` and friends: the store changes, and a
//! running browser is told to reload. Runs outside the sandbox, since the
//! file may be anywhere.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tracing::info;

use crate::Error;
use danube_extensions::store::{self, Replace, Store};

/// What was asked for, from the command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Install(PathBuf, Replace),
    Uninstall(String),
    List,
}

impl Command {
    /// The command `word` names, with what it takes from `rest`.
    pub fn parse(word: &str, rest: &mut impl Iterator<Item = String>) -> Option<Self> {
        match word {
            "install-extension" => match rest.next()? {
                flag if flag == "--replace" => {
                    Some(Command::Install(rest.next()?.into(), Replace::Anything))
                }
                file => Some(Command::Install(file.into(), Replace::Proven)),
            },
            "uninstall-extension" => rest.next().map(Command::Uninstall),
            "list-extensions" => Some(Command::List),
            _ => None,
        }
    }

    pub fn run(self, home: &Path, instance: &Path, lang: &str) -> Result<ExitCode, Error> {
        let changed = self
            .change(&Store::new(home), lang)
            .map_err(|e| Error::Extension(e.to_string()))?;
        if let Some(id) = changed {
            if !crate::tell_instance(instance, &serde_json::json!({"reload_extensions": id})) {
                info!("no Danube is running; the change applies at the next start");
            }
        }
        Ok(ExitCode::SUCCESS)
    }

    /// Does it to `store`, and returns the id of what changed.
    fn change(self, store: &Store, lang: &str) -> Result<Option<String>, store::Error> {
        match self {
            Command::Install(file, replace) => {
                let installed = store.install(&file, replace, lang)?;
                println!(
                    "Installed {} {} ({})",
                    installed.manifest.name, installed.manifest.version, installed.id
                );
                Ok(Some(installed.id))
            }
            Command::Uninstall(id) => {
                store.uninstall(&id)?;
                println!("Uninstalled {id}");
                Ok(Some(id))
            }
            Command::List => {
                for installed in store.list(lang) {
                    println!(
                        "{}\t{}\t{}\t{}",
                        installed.id,
                        installed.manifest.name,
                        installed.manifest.version,
                        if installed.enabled {
                            "enabled"
                        } else {
                            "disabled"
                        }
                    );
                }
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_is_asked_for() {
        let parse = |words: &str| {
            let mut words = words.split(' ').map(str::to_owned);
            Command::parse(&words.next()?, &mut words)
        };
        let install = |replace| Some(Command::Install("a.zip".into(), replace));
        assert_eq!(parse("install-extension a.zip"), install(Replace::Proven));
        assert_eq!(
            parse("install-extension --replace a.zip"),
            install(Replace::Anything)
        );
        assert_eq!(parse("install-extension"), None);
        assert_eq!(parse("list-extensions"), Some(Command::List));
    }
}
