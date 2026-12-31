//! The systems, and what each is called.

use app_support_common::sleep::Sleep;

/// A Linux system that app support runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Ubuntu,
    Fedora,
}

impl System {
    pub const fn all() -> [Self; 2] {
        [Self::Ubuntu, Self::Fedora]
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::all().into_iter().find(|system| system.key() == name)
    }

    /// Its name to people.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ubuntu => "Ubuntu",
            Self::Fedora => "Fedora",
        }
    }

    /// Its name to programs, its units' instance, and what the ids of its
    /// apps start with here.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ubuntu => "ubuntu",
            Self::Fedora => "fedora",
        }
    }

    /// The program that runs it, and its folders' name.
    pub const fn command(self) -> &'static str {
        match self {
            Self::Ubuntu => "ubuntu-app-support",
            Self::Fedora => "fedora-app-support",
        }
    }

    pub fn sleep(self) -> Sleep {
        Sleep::of(self.key())
    }

    /// Its ID in the desktop's settings (derisk's derisk-guests).
    pub fn app(self) -> String {
        format!("org.derisk.{}", self.key())
    }
}

#[cfg(test)]
mod tests;
