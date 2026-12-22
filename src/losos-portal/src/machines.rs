//! The machines libvirt runs, as the relay needs to know them.

use std::process::Command;

/// pm's metadata on a machine's libvirt definition.
const PM_MACHINE_NS: &str = "https://losos-project.github.io/xmlns/pm-machine/1";

/// A machine libvirt runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub name: String,
    /// libvirt's UUID for it, which a new machine under the same name does
    /// not get.
    pub uuid: String,
    /// The person it belongs to, when it was made for one.
    pub person: Option<String>,
}

impl Machine {
    /// The running machine whose vsock address is `cid`.
    pub fn at(cid: u32) -> Option<Machine> {
        let running = Self::virsh(&["list", "--name"])?;
        running
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .filter_map(|name| Self::virsh(&["dumpxml", name]).map(|xml| (name, xml)))
            .find(|(_, xml)| Self::answers(xml, cid))
            .and_then(|(name, xml)| Self::read(name, &xml))
    }

    fn virsh(args: &[&str]) -> Option<String> {
        let output = Command::new("virsh").arg("-q").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn answers(xml: &str, cid: u32) -> bool {
        let quoted = [format!("address='{cid}'"), format!("address=\"{cid}\"")];
        xml.lines()
            .any(|line| line.contains("<cid ") && quoted.iter().any(|a| line.contains(a)))
    }

    /// `name` as its definition describes it; none without a UUID, which
    /// every definition libvirt prints has.
    fn read(name: &str, xml: &str) -> Option<Machine> {
        Some(Machine {
            name: name.to_owned(),
            uuid: Self::element(xml, "uuid")?.to_owned(),
            person: Self::owner(xml).map(str::to_owned),
        })
    }

    /// The account named in `<pm:person>` under pm's metadata, whatever
    /// prefix libvirt gave its namespace.
    fn owner(xml: &str) -> Option<&str> {
        let at = xml.find(PM_MACHINE_NS)?;
        // `xmlns:pm='…'` or `xmlns="…"`, just before the namespace.
        let before = xml[..at].trim_end_matches(['\'', '"', '=']);
        let declaration = &before[before.rfind("xmlns")?..];
        let prefix = declaration
            .strip_prefix("xmlns:")
            .map(|p| format!("{p}:"))
            .unwrap_or_default();
        Self::element(&xml[at..], &format!("{prefix}person"))
    }

    /// The text of the first `tag` in `xml`.
    fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
        let (_, rest) = xml.split_once(&format!("<{tag}>"))?;
        let (text, _) = rest.split_once(&format!("</{tag}>"))?;
        Some(text.trim()).filter(|text| !text.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICES: &str = "<domain type='kvm' id='3'>\n  <name>agent-alice</name>\n  <uuid>6f0c2f0e-6a5b-4f0e-8a51-2b5d3f1c9a77</uuid>\n  <metadata>\n    <pm:machine xmlns:pm=\"https://losos-project.github.io/xmlns/pm-machine/1\">\n      <pm:person>alice</pm:person>\n    </pm:machine>\n  </metadata>\n  <devices><vsock>\n    <cid auto='no' address='4200'/>\n  </vsock></devices>\n</domain>";

    #[test]
    fn reads_a_machine_from_its_definition() {
        let machine = Machine::read("agent-alice", ALICES).unwrap();
        assert_eq!(machine.uuid, "6f0c2f0e-6a5b-4f0e-8a51-2b5d3f1c9a77");
        assert_eq!(machine.person.as_deref(), Some("alice"));
        assert!(Machine::answers(ALICES, 4200));
        assert!(!Machine::answers(ALICES, 420));
    }

    #[test]
    fn the_person_is_read_whatever_the_prefix() {
        let other = ALICES.replace("pm:", "m:").replace("xmlns:pm", "xmlns:m");
        assert_eq!(Machine::owner(&other), Some("alice"));
        let without = ALICES.replace("<pm:person>alice</pm:person>", "");
        assert_eq!(Machine::owner(&without), None);
        assert_eq!(Machine::owner("<domain><name>work</name></domain>"), None);
    }
}
