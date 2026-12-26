//! A request as the backends in the portal machine are given it: what they
//! show says which machine asks, and nothing a machine wants happens before
//! the person has answered.
//!
//! In a machine the person may have said yes to that machine's own
//! frontend, but only the machine says so. The backends take the host's
//! frontend at its word, so for a machine this asks for the dialog.

use std::collections::HashMap;
use std::path::Path;

use zvariant::{ObjectPath, OwnedValue, Value};

use crate::picture::Picture;
use crate::target::Target;
use crate::{path_from_uri, Body, ACCESS, ACCOUNT, FILE_CHOOSER, SCREENSHOT, WALLPAPER};

/// Who asks for what.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub interface: &'a str,
    pub method: &'a str,
    /// The machine that asks; none for the host's apps.
    pub machine: Option<&'a str>,
    /// The person's home, at the same path here as on the host.
    pub home: &'a Path,
}

type Options = HashMap<String, Value<'static>>;

impl Question<'_> {
    /// The request with its Request object at `handle`, a path of this bus's
    /// own, and no parent window: the app's is on another machine's display.
    ///
    /// # Errors
    /// If it does not read, or asks for what a machine may not have.
    pub fn prepare(&self, body: &Body, handle: &str) -> zbus::Result<Body> {
        let mut fields: Vec<Value> = body.fields()?.into_iter().map(Value::from).collect();
        if matches!(fields.first(), Some(Value::ObjectPath(_))) {
            fields[0] = Value::from(ObjectPath::try_from(handle)?.into_owned());
        }
        if matches!(fields.get(2), Some(Value::Str(_))) {
            fields[2] = Value::from("");
        }
        if let Some(machine) = self.machine {
            self.asked_by(machine, &mut fields)?;
        }
        if let (ACCESS, Some(Value::Str(title))) = (self.interface, fields.get(3)) {
            // GTK's backend takes this title as a printf format.
            fields[3] = Value::from(title.replace('%', "%%"));
        }
        Body::from_fields(fields)
    }

    /// What is different when `machine` asks. Where a dialog has no title
    /// of the app's, the machine's name goes before the app's.
    fn asked_by(&self, machine: &str, fields: &mut [Value<'static>]) -> zbus::Result<()> {
        match (self.interface, self.method) {
            // (handle, app_id, parent_window, title, and so on)
            (ACCESS, _) => Self::name(machine, fields, 3),
            // The same, then options.
            (FILE_CHOOSER, _) => {
                Self::name(machine, fields, 3)?;
                Self::files(fields)
            }
            // (handle, app_id, parent_window, options)
            (ACCOUNT, _) => Self::account(machine, fields),
            (SCREENSHOT, method) => {
                Self::name(machine, fields, 1)?;
                if method == "Screenshot" {
                    // derisk asks then, which it would leave to a frontend
                    // otherwise, or has the person frame what to share.
                    let target = Self::options(fields, 3)?
                        .remove("target")
                        .filter(Target::known);
                    let mut options =
                        Options::from([("interactive".to_owned(), Value::from(true))]);
                    options.extend(target.map(|target| ("target".to_owned(), target)));
                    *Self::field(fields, 3)? = Value::from(options);
                }
                Ok(())
            }
            // (handle, app_id, parent_window, uri, options)
            (WALLPAPER, _) => {
                Self::name(machine, fields, 1)?;
                let uploads = Picture::uploads(self.home, machine);
                let own = path_from_uri(Self::text(fields, 3)?)
                    .is_some_and(|path| path.parent() == Some(&uploads));
                if !own {
                    return Err(Self::refused("not a picture this machine sent"));
                }
                let mut options = Self::options(fields, 4)?;
                options.insert("show-preview".to_owned(), Value::from(true));
                fields[4] = Value::from(options);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// GTK's dialog names only apps installed beside it, and an app in a
    /// machine never is. Its reason is the machine's own text, shown as it
    /// came, so that is where the names go.
    fn account(machine: &str, fields: &mut [Value<'static>]) -> zbus::Result<()> {
        Self::name(machine, fields, 1)?;
        let mut reason = Self::text(fields, 1)?.to_owned();
        let mut options = Self::options(fields, 3)?;
        if let Some(Value::Str(given)) = options.get("reason") {
            reason = format!("{reason}: {given}");
        }
        options.insert("reason".to_owned(), Value::from(reason));
        fields[1] = Value::from("");
        fields[3] = Value::from(options);
        Ok(())
    }

    /// A file dialog opens where the person left it, not where a machine
    /// says, and a name a machine gives is a name and no way elsewhere.
    fn files(fields: &mut [Value<'static>]) -> zbus::Result<()> {
        let mut options = Self::options(fields, 4)?;
        options.remove("current_folder");
        options.remove("current_file");
        let named = match options.get("current_name") {
            Some(Value::Str(name)) => name.is_empty() || Self::plain(name.as_bytes()),
            other => other.is_none(),
        };
        // The dialog asks only for a folder and never shows these, so a
        // hidden file is refused as well.
        let hidden = match options.get("files") {
            Some(files) => Vec::<Vec<u8>>::try_from(files.try_clone()?)?
                .iter()
                .map(|name| name.split(|byte| *byte == 0).next().unwrap_or_default())
                .any(|name| name.starts_with(b".") || !Self::plain(name)),
            None => false,
        };
        if !named || hidden {
            return Err(Self::refused("not a file name a machine may give"));
        }
        fields[4] = Value::from(options);
        Ok(())
    }

    /// Whether `name` is one part of a path.
    fn plain(name: &[u8]) -> bool {
        !matches!(name, b"" | b"." | b"..") && !name.contains(&b'/')
    }

    /// Puts the machine's name before the text in field `at`.
    fn name(machine: &str, fields: &mut [Value<'static>], at: usize) -> zbus::Result<()> {
        let text = match Self::text(fields, at)? {
            "" => "an app",
            text => text,
        };
        fields[at] = Value::from(format!("{machine}: {text}"));
        Ok(())
    }

    fn field<'f>(
        fields: &'f mut [Value<'static>],
        at: usize,
    ) -> zbus::Result<&'f mut Value<'static>> {
        fields
            .get_mut(at)
            .ok_or_else(|| Self::refused("not a request this portal knows"))
    }

    fn text<'f>(fields: &'f [Value<'static>], at: usize) -> zbus::Result<&'f str> {
        match fields.get(at) {
            Some(Value::Str(text)) => Ok(text.as_str()),
            _ => Err(Self::refused("not a request this portal knows")),
        }
    }

    fn options(fields: &[Value<'static>], at: usize) -> zbus::Result<Options> {
        match fields.get(at) {
            Some(Value::Dict(options)) => {
                let options = HashMap::<String, OwnedValue>::try_from(options.try_clone()?)?;
                Ok(options
                    .into_iter()
                    .map(|(key, value)| (key, Value::from(value)))
                    .collect())
            }
            _ => Err(Self::refused("not a request this portal knows")),
        }
    }

    fn refused(why: &str) -> zbus::Error {
        zbus::Error::Failure(why.to_owned())
    }
}

#[cfg(test)]
mod tests;
