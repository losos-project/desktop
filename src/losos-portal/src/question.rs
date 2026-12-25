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
    /// The request with its Request object at `handle`, a path of this
    /// bus's own, and no parent window: the app's is on another machine's
    /// display, and means nothing here.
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
        Body::from_fields(fields)
    }

    /// What is different when `machine` asks. Where a dialog has no title
    /// of the app's, the machine's name goes before the app's.
    fn asked_by(&self, machine: &str, fields: &mut [Value<'static>]) -> zbus::Result<()> {
        match (self.interface, self.method) {
            // (handle, app_id, parent_window, title, and so on)
            (FILE_CHOOSER | ACCESS, _) => Self::name(machine, fields, 3),
            // (handle, app_id, parent_window, options)
            (ACCOUNT, _) => Self::account(machine, fields),
            (SCREENSHOT, method) => {
                Self::name(machine, fields, 1)?;
                if method == "Screenshot" {
                    // derisk's picker, which shares what the person frames;
                    // without it the whole screen goes, unasked.
                    let options = Options::from([("interactive".to_owned(), Value::from(true))]);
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
