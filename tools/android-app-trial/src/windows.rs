//! What Android says of the windows on the phone. Some that look like an
//! app's from outside are Android's own.

/// The answer to `dumpsys window windows`.
pub struct Windows(String);

impl Windows {
    /// What a result says of a window that the app hides.
    pub const fn hidden() -> &'static str {
        "Its window is marked secure, so Android draws it black here."
    }

    pub fn new(said: String) -> Self {
        Self(said)
    }

    /// Whether the app forbids pictures of its window. Such a window is
    /// black on a display that isn't the phone's own.
    pub fn hide(&self, package: &str) -> bool {
        self.0.split("Window #").any(|window| {
            let mut words = window.split([' ', '=', '\n', '\r']);
            window.contains(package) && words.any(|word| word == "SECURE")
        })
    }

    /// Whether Android says that the app stopped.
    pub fn tell_a_stop(&self, package: &str) -> bool {
        self.names("Application Error: ", package)
            || self.names("Application Not Responding: ", package)
    }

    /// Whether Android shows the app's icon until the app has drawn itself.
    pub fn show_a_start(&self, package: &str) -> bool {
        self.names("Splash Screen ", package)
    }

    /// Whether one's title is `title` and then `package`, and no longer name.
    fn names(&self, title: &str, package: &str) -> bool {
        let mut rests = self.0.split(title).skip(1);
        rests.any(|rest| {
            let after = rest.strip_prefix(package);
            after.is_some_and(|after| !after.starts_with(|c: char| c == '.' || c.is_alphanumeric()))
        })
    }
}

#[cfg(test)]
mod tests;
