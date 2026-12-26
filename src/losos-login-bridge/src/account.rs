//! Root's half of adding and changing people's accounts (`losos-account`,
//! run through losos-admin-call; docs/users.md).
//!
//! homed takes a whole user record, which says where the home goes and which
//! groups it is in. A caller names a person here, and at most their full
//! name, password and role. The rest is this computer's.

mod password_age;

use crate::{
    homed::{self, Known},
    Error,
};
use password_age::PasswordAge;
use std::path::Path;

/// Whether someone administers the computer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Administrator,
    Standard,
}

impl Role {
    fn parse(word: &str) -> Result<Self, Error> {
        match word {
            "administrator" => Ok(Self::Administrator),
            "standard" => Ok(Self::Standard),
            _ => Err(Error::new(Order::USAGE)),
        }
    }

    /// The groups someone who has `current` should be in: `wheel` as the
    /// role says, and the ones every account here gets.
    fn groups(self, current: &[String], device: &[String]) -> Vec<String> {
        let mut groups = homed::groups(current, self == Self::Administrator);
        groups.extend(device.iter().filter(|g| !current.contains(g)).cloned());
        groups
    }
}

/// What to do to an account.
enum Change {
    Create {
        real_name: String,
        password: String,
        role: Role,
    },
    Rename(String),
    Role(Role),
}

/// One call: a person's user name, and the change to their account.
pub struct Order {
    user: String,
    change: Change,
}

impl Order {
    const USAGE: &'static str = "usage: losos-account create <user> administrator|standard | \
        rename <user> | administrator <user> | standard <user>";

    /// Reads a call. `input` is the full name for `rename`, and the full
    /// name and the password, a line each, for `create`.
    ///
    /// # Errors
    /// When it is not a call, or a name or password homed would not take.
    pub fn parse(args: &[&str], input: &str) -> Result<Self, Error> {
        let (user, change) = match args {
            ["create", user, role] => {
                let (real_name, password) = input
                    .split_once('\n')
                    .ok_or_else(|| Error::new("There is no password on standard input."))?;
                let change = Change::Create {
                    real_name: Self::real_name(real_name)?,
                    password: Self::password(password)?,
                    role: Role::parse(role)?,
                };
                (user, change)
            }
            ["rename", user] => (user, Change::Rename(Self::real_name(input)?)),
            [role, user] => (user, Change::Role(Role::parse(role)?)),
            _ => return Err(Error::new(Self::USAGE)),
        };
        Ok(Self {
            user: Self::user_name(user)?,
            change,
        })
    }

    /// systemd's rule for a user name, which is what homed holds every
    /// account to. None can be read as an option.
    fn user_name(name: &str) -> Result<String, Error> {
        let mut chars = name.chars();
        let valid = name.len() <= 31
            && chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        valid
            .then(|| name.to_owned())
            .ok_or_else(|| Error::new("That is not a user name."))
    }

    /// Whether a service in `units` has the name. One with `DynamicUser`
    /// would run as the account that took it.
    fn is_service(name: &str, units: &Path) -> bool {
        ["", "@"]
            .iter()
            .any(|kind| units.join(format!("{name}{kind}.service")).exists())
    }

    fn real_name(name: &str) -> Result<String, Error> {
        let name = name.trim();
        if name.is_empty()
            || name.len() > 255
            || name.contains(|c: char| c == ':' || c.is_control())
        {
            return Err(Error::new("That is not a full name."));
        }
        Ok(name.to_owned())
    }

    fn password(line: &str) -> Result<String, Error> {
        let password = line.strip_suffix('\n').unwrap_or(line);
        if password.is_empty() || password.contains(['\n', '\0']) {
            return Err(Error::new("That is not a password."));
        }
        Ok(password.to_owned())
    }

    /// Does it, as root.
    ///
    /// # Errors
    /// With homed's reason, or that it keeps no such account.
    pub fn run(&self) -> Result<(), Error> {
        if matches!(self.change, Change::Create { .. })
            && Self::is_service(&self.user, Path::new("/etc/systemd/system"))
        {
            return Err(Error::new(
                "That user name belongs to the system. Choose another.",
            ));
        }
        let member_of = match (&self.change, homed::lookup(&self.user)) {
            (Change::Create { .. }, _) => Vec::new(),
            (_, Known::Home(record)) => record.member_of,
            _ => return Err(Error::new(format!("homed keeps no account {}.", self.user))),
        };
        let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
        let args = self.homectl_args(
            &member_of,
            &homed::device_groups(&groups),
            &PasswordAge::system(),
        );
        match &self.change {
            Change::Create { password, .. } => homed::homectl(&args, &[("NEWPASSWORD", password)]),
            _ => homed::homectl(&args, &[]),
        }
    }

    /// homectl's command line, for someone in the groups `member_of`. A
    /// change goes to homed's own copy of the record (`--offline`), so it
    /// holds whether or not their home is open.
    fn homectl_args(
        &self,
        member_of: &[String],
        device: &[String],
        age: &PasswordAge,
    ) -> Vec<String> {
        let real_name = |name: &str| format!("--real-name={name}");
        let groups = |role: Role| {
            let groups = role.groups(member_of, device);
            format!("--member-of={}", groups.join(","))
        };
        let (verb, options) = match &self.change {
            Change::Create {
                real_name: name,
                role,
                ..
            } => {
                let mut options = vec![real_name(name), groups(*role)];
                options.extend(age.homectl_args());
                ("create", options)
            }
            Change::Rename(name) => ("update", vec!["--offline".to_owned(), real_name(name)]),
            Change::Role(role) => ("update", vec!["--offline".to_owned(), groups(*role)]),
        };
        [verb.to_owned(), self.user.clone()]
            .into_iter()
            .chain(options)
            .collect()
    }
}

#[cfg(test)]
mod tests;
