// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! A phone's first contact with Google, before anyone signs in on it: the
//! check-in, which gives it a number, and the header every later request
//! carries.

use std::{
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{Compression, write::GzEncoder};

use crate::{error::Error, http::Client, locale::Locale};

use super::{
    device::Device,
    wire::{Fields, Message},
};

pub struct Session<'a> {
    device: &'a Device,
    locale: Locale,
    /// The phone's number. It lasts for one install and is kept nowhere, so
    /// two installs have nothing in common.
    number: u64,
}

impl<'a> Session<'a> {
    pub fn open(client: &Client, device: &'a Device) -> Result<Self, Error> {
        let locale = Locale::of_session();
        let answer = client.post(
            "https://android.clients.google.com/checkin",
            &[
                ("app", "com.google.android.gms".to_owned()),
                ("User-Agent", device.agent()),
                ("Content-Type", "application/x-protobuffer".to_owned()),
            ],
            &Self::checkin(device, &locale),
            4,
        )?;
        let number = Fields(&answer)
            .number(7)
            .filter(|number| *number != 0)
            .ok_or_else(|| {
                Error::Unexpected("Google Play", "a check-in without a number".into())
            })?;
        Ok(Self {
            device,
            locale,
            number,
        })
    }

    /// What the phone says of itself.
    pub fn checkin(device: &Device, locale: &Locale) -> Vec<u8> {
        let checkin = Message::default()
            .message(1, &device.build(Self::now().as_secs()))
            .number(2, 0)
            .bytes(8, "mobile-notroaming")
            .number(9, 0);
        let request = Message::default()
            .number(2, 0)
            .message(4, &checkin)
            .bytes(6, format!("{}_{}", locale.language, locale.country))
            .bytes(12, "UTC")
            .number(14, 3)
            .message(18, &device.configuration())
            .number(20, 0);
        request.done()
    }

    pub fn headers(&self) -> Vec<(&'static str, String)> {
        vec![
            ("User-Agent", self.device.system_agent()),
            ("accept-language", self.locale.tag()),
            ("x-dfe-userlanguages", self.locale.tag()),
            ("x-ps-rh", self.header()),
        ]
    }

    /// What a phone without an account sends in the place of one: when, from
    /// where, and which phone.
    fn header(&self) -> String {
        let now = Self::now();
        let time = Message::default()
            .number(1, now.as_secs())
            .number(2, now.subsec_nanos().into());
        let nested = Message::default()
            .message(1, &Message::default().message(1, &time))
            .message(2, &time);
        let times = Self::packed(Message::default().message(6, &nested));
        let entry = Message::default()
            .bytes(1, &self.locale.country)
            .message(2, &time);
        let place = Message::default()
            .number(2, 1)
            .number(3, 2)
            .bytes(4, "")
            .message(8, &entry)
            .message(9, &entry)
            .number(11, 0);
        let system = Message::default()
            .number(1, self.device.number("sdk"))
            .bytes(2, self.device.text("build"))
            .bytes(3, self.device.text("release"))
            .number(4, self.device.number("play-code"));
        let meta = Message::default()
            .message(1, &system)
            .bytes(2, "")
            .number(3, 1);
        let phone = Message::default()
            .bytes(1, self.device.text("device"))
            .bytes(2, self.device.text("hardware"))
            .bytes(3, self.device.text("model"))
            .bytes(4, format!("Finsky/{}", self.device.text("play-name")))
            .bytes(5, self.device.text("product"))
            .number(6, self.number)
            .bytes(7, self.device.text("fingerprint"));
        let request = Message::default().bytes(1, Self::name()).number(2, 2);
        Self::packed(
            Message::default()
                .message(1, &Message::default().bytes(1, times))
                .message(11, &Message::default().bytes(1, Self::packed(place)))
                .message(12, &Message::default().number(1, 5))
                .bytes(14, "")
                .message(20, &meta)
                .message(21, &phone)
                .message(27, &request),
        )
    }

    fn packed(message: Message) -> String {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        // Writing to memory cannot fail.
        let _ = gzip.write_all(&message.done());
        URL_SAFE_NO_PAD.encode(gzip.finish().unwrap_or_default())
    }

    /// A random UUID, from the kernel.
    fn name() -> String {
        let name = std::fs::read_to_string("/proc/sys/kernel/random/uuid");
        name.unwrap_or_default().trim().to_owned()
    }

    fn now() -> std::time::Duration {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
    }
}
