// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! The virtual phone, described to Google Play as what it is. Google then
//! offers what runs on it, in the form its processor takes.

use std::collections::BTreeMap;

use crate::{error::Error, tool::Tool};

use super::wire::Message;

/// What `android-app-support device` reads out of the running phone: a
/// `name=value` on each line, and lists between commas.
pub struct Device(BTreeMap<String, String>);

/// A touch screen, as the protocol numbers them.
enum Touch {
    Finger = 3,
}

enum Keyboard {
    Letters = 2,
}

enum Navigation {
    None = 1,
}

/// How large the screen is: a phone's.
enum Layout {
    Normal = 2,
}

impl Device {
    pub fn of_guest() -> Result<Self, Error> {
        let output = Tool::named("android-app-support").output(&["device"])?;
        Self::read(&String::from_utf8_lossy(&output))
    }

    pub fn read(text: &str) -> Result<Self, Error> {
        let values: BTreeMap<String, String> = text
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
            .collect();
        let device = Self(values);
        for name in ["fingerprint", "sdk", "abis", "play-code"] {
            if device.text(name).is_empty() {
                let why = format!("it did not say its {name}");
                return Err(Error::Tool("android-app-support", why));
            }
        }
        Ok(device)
    }

    pub fn text(&self, name: &str) -> &str {
        self.0.get(name).map_or("", String::as_str)
    }

    pub fn number(&self, name: &str) -> u64 {
        self.text(name).parse().unwrap_or_default()
    }

    fn list(&self, name: &str) -> impl Iterator<Item = &str> {
        self.text(name).split(',').filter(|value| !value.is_empty())
    }

    /// How Google Play's app names itself on this phone.
    pub fn agent(&self) -> String {
        format!(
            "Android-Finsky/{} (api=3,versionCode={},sdk={},device={},hardware={},product={},\
             platformVersionRelease={},model={},buildId={},isWideScreen=0,supportedAbis={})",
            self.text("play-name"),
            self.text("play-code"),
            self.text("sdk"),
            self.text("device"),
            self.text("hardware"),
            self.text("product"),
            self.text("release"),
            self.text("model"),
            self.text("build"),
            self.text("abis").replace(',', ";"),
        )
    }

    /// How Android itself does.
    pub fn system_agent(&self) -> String {
        format!(
            "Dalvik/2.1.0 (Linux; U; Android {}; {} {} Build/{})",
            self.text("sdk"),
            self.text("brand"),
            self.text("model"),
            self.text("build"),
        )
    }

    /// What it has and can do, by which Google Play picks files.
    pub fn configuration(&self) -> Message {
        let features = |message: Message| {
            self.list("features").fold(message, |message, name| {
                message.message(26, &Message::default().bytes(1, name).number(2, 0))
            })
        };
        let message = Message::default()
            .number(1, Touch::Finger as u64)
            .number(2, Keyboard::Letters as u64)
            .number(3, Navigation::None as u64)
            .number(4, Layout::Normal as u64)
            .number(5, 1)
            .number(6, 0)
            .number(7, self.number("density"))
            .number(8, self.number("gl"))
            .each(9, self.list("libraries"))
            .each(10, self.list("features"))
            .each(11, self.list("abis"))
            .number(12, self.number("width"))
            .number(13, self.number("height"))
            .each(14, self.list("locales"))
            .each(15, self.list("gl-extensions"))
            .number(16, 0)
            .number(19, 0)
            .number(20, self.number("kilobytes") * 1024)
            .number(21, self.number("cores"));
        features(message)
    }

    pub fn build(&self, seconds: u64) -> Message {
        Message::default()
            .bytes(1, self.text("fingerprint"))
            .bytes(2, self.text("hardware"))
            .bytes(3, self.text("brand"))
            .bytes(4, self.text("radio"))
            .bytes(5, self.text("bootloader"))
            .bytes(6, "android-google")
            .number(7, seconds)
            .number(8, self.number("services"))
            .bytes(9, self.text("device"))
            .number(10, self.number("sdk"))
            .bytes(11, self.text("model"))
            .bytes(12, self.text("manufacturer"))
            .bytes(13, self.text("product"))
            .number(14, 0)
    }
}
