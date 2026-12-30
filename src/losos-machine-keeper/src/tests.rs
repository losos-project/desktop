//! Definitions as libvirt left them, and what QEMU is told of them.

mod arguments;
mod carrying;
mod keeping;

use std::{collections::BTreeMap, path::Path};

use serde_json::Value;

use crate::{
    arguments::{Arguments, Given},
    definition::{Definition, Extra},
};

/// Definitions as libvirt wrote them down.
enum Kept {}

impl Kept {
    fn windows() -> &'static str {
        include_str!("tests/win.xml")
    }

    fn gaming() -> &'static str {
        include_str!("tests/gaming-lg.xml")
    }

    fn monitor() -> &'static str {
        include_str!("tests/gaming-monitor.xml")
    }

    fn gpu() -> &'static str {
        include_str!("tests/gpu.xml")
    }

    fn bios() -> &'static str {
        include_str!("tests/bios.xml")
    }

    fn all() -> [&'static str; 5] {
        [
            Kept::windows(),
            Kept::gaming(),
            Kept::monitor(),
            Kept::gpu(),
            Kept::bios(),
        ]
    }

    /// What a machine of a computer with KVM is given.
    fn given(machine: &Definition) -> Given {
        let tpm = machine.devices().has(Extra::Tpm);
        let screen = Path::new("/run/losos-machine-screens/test");
        Given::new(true, Path::new("/run/losos-vm/test"), screen)
            .firmware(Some(("/fw/code.fd".to_owned(), "/fw/vars.fd".to_owned())))
            .cid(machine.devices().vsock().is_some().then_some(70000))
            .ports(vec![
                "vnet-test".to_owned();
                machine.devices().cards().len()
            ])
            .tpm(tpm.then(|| "/run/tpm.sock".to_owned()))
    }

    fn arguments(xml: &str) -> Arguments {
        let machine = Definition::read(xml).unwrap();
        Arguments::of(&machine, &Kept::given(&machine)).unwrap()
    }

    /// One word on a line, the keys of its JSON in the alphabet's order: another
    /// crate of the workspace may have `serde_json` keep the order they came in.
    fn words(arguments: &Arguments) -> String {
        let words = arguments.words().iter().map(|word| {
            serde_json::from_str(word).map_or_else(
                |_| word.clone(),
                |json: Value| Kept::in_order(json).to_string(),
            )
        });
        words.collect::<Vec<_>>().join("\n")
    }

    fn in_order(json: Value) -> Value {
        match json {
            Value::Object(keys) => {
                let keys = keys
                    .into_iter()
                    .map(|(key, value)| (key, Kept::in_order(value)));
                Value::Object(keys.collect::<BTreeMap<_, _>>().into_iter().collect())
            }
            Value::Array(values) => values.into_iter().map(Kept::in_order).collect(),
            other => other,
        }
    }
}
