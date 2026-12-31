//! Which files each program opens, from what programs say when they are
//! installed.

use std::collections::{BTreeSet, HashMap};

use winreg::enums::HKEY_CLASSES_ROOT;
use winreg::RegKey;

/// The endings of the files that each program opens, by the program's path in
/// lower case.
pub struct Opens(HashMap<String, BTreeSet<String>>);

impl Opens {
    /// What Windows knows now.
    pub fn registered() -> Self {
        let classes = RegKey::predef(HKEY_CLASSES_ROOT);
        let mut own = Self(HashMap::new());
        let endings = classes.enum_keys().flatten().filter(|k| k.starts_with('.'));
        for ending in endings {
            let Ok(key) = classes.open_subkey(&ending) else {
                continue;
            };
            let mut kinds: Vec<String> = key.get_value("").into_iter().collect();
            if let Ok(others) = key.open_subkey("OpenWithProgids") {
                kinds.extend(others.enum_values().flatten().map(|(name, _)| name));
            }
            for kind in kinds.iter().filter(|kind| !kind.is_empty()) {
                if let Some(program) = Self::program(&classes, kind) {
                    own.add(program, &ending);
                }
            }
        }
        own.add_applications(&classes);
        own
    }

    /// Programs can also name the endings themselves, by their file's name.
    fn add_applications(&mut self, classes: &RegKey) {
        let Ok(applications) = classes.open_subkey("Applications") else {
            return;
        };
        for name in applications.enum_keys().flatten() {
            let types = applications.open_subkey(format!("{name}\\SupportedTypes"));
            let (Ok(types), Some(program)) = (types, Self::program(&applications, &name)) else {
                continue;
            };
            for (ending, _) in types.enum_values().flatten() {
                self.add(program.clone(), &ending);
            }
        }
    }

    fn add(&mut self, program: String, ending: &str) {
        let endings = self.0.entry(program).or_default();
        endings.insert(ending.to_lowercase());
    }

    /// The program that opens files of a kind, in lower case.
    fn program(classes: &RegKey, kind: &str) -> Option<String> {
        let command: String = classes
            .open_subkey(format!("{kind}\\shell\\open\\command"))
            .ok()?
            .get_value("")
            .ok()?;
        let command = command.trim().to_lowercase();
        let program = match command.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?.0,
            // A path with spaces and no quotes ends where `.exe` does.
            None => command.get(..command.find(".exe")? + 4)?,
        };
        Some(program.to_owned())
    }

    /// The endings of the files `program` opens.
    pub fn of(&self, program: &str) -> Vec<String> {
        let endings = self.0.get(&program.to_lowercase());
        endings.into_iter().flatten().cloned().collect()
    }
}
