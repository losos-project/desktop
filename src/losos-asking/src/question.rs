//! What a dialog says.

use std::collections::HashMap;

use losos_words::t;
use zbus::zvariant::Value;

/// A yes or no question.
#[derive(Clone, Debug)]
pub struct Question {
    app: String,
    window: String,
    title: String,
    subtitle: String,
    text: String,
    yes: String,
    no: String,
    icon: String,
}

impl Question {
    #[must_use]
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            app: String::new(),
            window: String::new(),
            title: title.into(),
            subtitle: String::new(),
            text: text.into(),
            yes: t!("Allow").to_owned(),
            no: t!("Don't Allow").to_owned(),
            icon: "dialog-question".to_owned(),
        }
    }

    /// The app that wants to know, by its ID, and the line under the title.
    #[must_use]
    pub fn from_app(self, app: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            app: app.into(),
            subtitle: subtitle.into(),
            ..self
        }
    }

    /// The window the dialog belongs to, as portals name one.
    #[must_use]
    pub fn over(self, window: impl Into<String>) -> Self {
        Self {
            window: window.into(),
            ..self
        }
    }

    #[must_use]
    pub fn with_buttons(self, yes: impl Into<String>, no: impl Into<String>) -> Self {
        Self {
            yes: yes.into(),
            no: no.into(),
            ..self
        }
    }

    #[must_use]
    pub fn with_icon(self, icon: impl Into<String>) -> Self {
        Self {
            icon: icon.into(),
            ..self
        }
    }

    /// The access dialog's arguments after its handle.
    pub(crate) fn arguments(&self) -> [&str; 5] {
        [
            &self.app,
            &self.window,
            &self.title,
            &self.subtitle,
            &self.text,
        ]
    }

    pub(crate) fn options(&self) -> HashMap<&'static str, Value<'_>> {
        HashMap::from([
            ("grant_label", Value::from(self.yes.as_str())),
            ("deny_label", Value::from(self.no.as_str())),
            ("icon", Value::from(self.icon.as_str())),
        ])
    }
}
