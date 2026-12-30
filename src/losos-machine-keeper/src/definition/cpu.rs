//! The processors.

use crate::{Error, Result, definition::Element};

/// How many processors, and how they are arranged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cpus {
    /// All of them.
    pub count: u32,
    /// Cores in each socket and threads in each core, when it says so.
    pub cores: Option<(u32, u32)>,
}

impl Cpus {
    pub(super) fn read(domain: Element) -> Result<Cpus> {
        let count = domain
            .child("vcpu")
            .and_then(Element::text)
            .map_or(Ok(1), str::parse)
            .ok()
            .filter(|count| (1..=1024).contains(count))
            .ok_or_else(|| Error::Definition("its <vcpu> is no number".to_owned()))?;
        let cores = match domain.child("cpu").and_then(|cpu| cpu.child("topology")) {
            Some(topology) => Some((
                topology.small("cores")?.unwrap_or(1),
                topology.small("threads")?.unwrap_or(1),
            )),
            None => None,
        };
        Ok(Cpus { count, cores })
    }
}

/// The processor the machine sees.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cpu {
    /// A model of QEMU's. Without one, the computer's own.
    pub model: Option<String>,
    /// Features asked for or taken away.
    pub features: Vec<(String, bool)>,
    /// Whether it sees the computer's own caches.
    pub caches: bool,
}

impl Cpu {
    pub(super) fn read(domain: Element) -> Result<Cpu> {
        let Some(cpu) = domain.child("cpu") else {
            return Ok(Cpu {
                model: None,
                features: Vec::new(),
                caches: false,
            });
        };
        cpu.only(&[
            "model",
            "feature",
            "topology",
            "cache",
            "vendor",
            "maxphysaddr",
        ])?;
        let model = match cpu.attribute("mode") {
            // The computer's own processor, or as near as emulation comes.
            Some("host-passthrough" | "host-model" | "maximum") => None,
            Some("custom") | None => cpu
                .child("model")
                .and_then(Element::text)
                .map(Cpu::word)
                .transpose()?,
            Some(_) => return Err(cpu.unsupported("mode")),
        };
        let features = cpu
            .each("feature")
            .map(|feature| {
                let wanted = !matches!(feature.attribute("policy"), Some("disable" | "forbid"));
                Ok((Cpu::word(feature.required("name")?)?, wanted))
            })
            .collect::<Result<_>>()?;
        Ok(Cpu {
            model,
            features,
            caches: cpu.of("cache", "mode") == Some("passthrough"),
        })
    }

    /// A word that can stand between two commas.
    pub(super) fn word(text: &str) -> Result<String> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
        if text.is_empty() || !text.bytes().all(plain) {
            return Err(Error::Name(text.to_owned()));
        }
        Ok(text.to_owned())
    }
}
