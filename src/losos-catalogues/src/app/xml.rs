//! The AppStream XML that says what an app is.

use std::fmt::Write;

use super::App;
use crate::source::{Platform, Source};

impl App {
    /// The whole catalogue, as Flathub's is written.
    pub fn catalogue(source: Source, apps: &[Self]) -> String {
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        // Writing to a String cannot fail.
        let _ = writeln!(
            xml,
            "<components version=\"0.8\" origin=\"{}\">",
            source.key()
        );
        for app in apps {
            app.write(source, &mut xml);
        }
        xml.push_str("</components>\n");
        xml
    }

    fn write(&self, source: Source, xml: &mut String) {
        let key = source.key();
        xml.push_str("<component type=\"desktop-application\">\n");
        Self::element(xml, "id", &format!("{key}/{}", self.id));
        Self::element(xml, "name", &self.name);
        Self::element(xml, "summary", &self.summary);
        if !self.developer.is_empty() {
            xml.push_str("<developer>");
            Self::element(xml, "name", &self.developer);
            xml.push_str("</developer>\n");
        }
        Self::element(xml, "project_license", &self.license);
        Self::marked(xml, "url", "type=\"homepage\"", &self.homepage);
        self.write_description(xml);
        Self::list(xml, "categories", "category", &self.categories);
        Self::list(xml, "keywords", "keyword", &self.keywords);
        if !self.screenshots.is_empty() {
            xml.push_str("<screenshots>\n");
            for url in &self.screenshots {
                xml.push_str("<screenshot>");
                Self::marked(xml, "image", "type=\"source\"", url);
                xml.push_str("</screenshot>\n");
            }
            xml.push_str("</screenshots>\n");
        }
        if !self.version.is_empty() {
            let version = Self::escaped(&self.version);
            let _ = writeln!(xml, "<releases><release version=\"{version}\"/></releases>");
        }
        Self::marked(
            xml,
            "bundle",
            "type=\"losos-catalogues\"",
            &format!("{key}/{}", self.id),
        );
        self.write_custom(source, xml);
        xml.push_str("</component>\n");
    }

    fn write_description(&self, xml: &mut String) {
        if self.description.is_empty() {
            return;
        }
        xml.push_str("<description>\n");
        for paragraph in self.description.split("\n\n") {
            Self::element(xml, "p", paragraph.trim());
        }
        xml.push_str("</description>\n");
    }

    /// What AppStream has no element for.
    fn write_custom(&self, source: Source, xml: &mut String) {
        xml.push_str("<custom>\n");
        let package = if source.platform() != Platform::Android {
            ""
        } else if self.package.is_empty() {
            &self.id
        } else {
            &self.package
        };
        for (key, value) in [
            ("losos::platform", source.platform().key()),
            ("losos::source", source.title()),
            ("losos::package", package),
            ("losos::price", &self.price),
            ("losos::problem", &self.problem),
            ("losos::icon", if self.icon { "yes" } else { "" }),
            ("losos::unchecked", if self.checked { "" } else { "yes" }),
        ] {
            Self::marked(xml, "value", &format!("key=\"{key}\""), value);
        }
        xml.push_str("</custom>\n");
    }

    fn list(xml: &mut String, outer: &str, inner: &str, values: &[String]) {
        if values.is_empty() {
            return;
        }
        let _ = writeln!(xml, "<{outer}>");
        for value in values {
            Self::element(xml, inner, value);
        }
        let _ = writeln!(xml, "</{outer}>");
    }

    fn element(xml: &mut String, name: &str, text: &str) {
        if !text.is_empty() {
            let _ = writeln!(xml, "<{name}>{}</{name}>", Self::escaped(text));
        }
    }

    fn marked(xml: &mut String, name: &str, attribute: &str, text: &str) {
        if !text.is_empty() {
            let _ = writeln!(xml, "<{name} {attribute}>{}</{name}>", Self::escaped(text));
        }
    }

    /// Text for XML, without the control characters XML cannot hold at all.
    fn escaped(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\n' | '\t' => out.push(c),
                c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
                c => out.push(c),
            }
        }
        out
    }
}
