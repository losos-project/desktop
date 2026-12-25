//! What a running machine's domain XML says about its network: which group
//! its label puts it in, and the host's end of each of its network cards.

/// The XML namespace pm records a machine's label and template in (pm's
/// libvirt plugin, `LABEL_NAMESPACE`).
const PM_NAMESPACE: &str = "https://losos-project.github.io/xmlns/pm-machine/1";

/// The template the LosOS boxes machine is made from (losos-boxes.nix),
/// whose machine every other one may reach.
const BOXES_TEMPLATE: &str = "losos-boxes";

/// The labels pm gives machines. Red is the untrusted one (docs/hypervisor.md).
pub const LABELS: [&str; 8] = [
    "red", "orange", "yellow", "green", "gray", "blue", "purple", "black",
];

/// Which machines a machine's cards may reach, by their set in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// A labelled machine: those with the same label, the LosOS boxes
    /// machine, the host's DNS and the networks past it.
    Label(&'static str),
    /// Red: the host's DHCP and DNS and the internet, nothing private.
    Untrusted,
    /// The LosOS boxes machine, which every other machine but a red one
    /// reaches the boxes through.
    Boxes,
    /// A machine pm did not make, such as one from virt-manager, which has
    /// no label: the others without one, as a label of its own.
    Unlabelled,
}

impl Group {
    /// The table's set its cards go in.
    pub fn set(self) -> &'static str {
        match self {
            Group::Label(label) => label,
            Group::Untrusted => "red",
            Group::Boxes => "boxes",
            Group::Unlabelled => "unlabelled",
        }
    }

    /// Whether its cards are in the trusted set, which spares them red's
    /// limits.
    pub fn trusted(self) -> bool {
        self != Group::Untrusted
    }
}

/// A running machine, as far as its network goes.
#[derive(Debug, PartialEq, Eq)]
pub struct Machine {
    pub group: Group,
    /// The host's ends of its cards, `vnet3` and the like.
    pub ports: Vec<String>,
    /// Each card's guest MAC and the host's end of its port.
    pub macs: Vec<(String, String)>,
}

/// Why a domain's XML could not be read.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum Error {
    #[error("libvirt's domain XML does not parse")]
    #[diagnostic(code(losos_machine_labels::xml))]
    Xml(#[from] roxmltree::Error),
}

/// Reads `xml`, a running domain's definition as libvirt gives its hooks.
pub fn read(xml: &str) -> Result<Machine, Error> {
    let doc = roxmltree::Document::parse(xml)?;
    let pm = doc
        .descendants()
        .find(|n| n.has_tag_name((PM_NAMESPACE, "machine")));
    let child =
        |name: &str| pm.and_then(|pm| pm.children().find(|n| n.has_tag_name((PM_NAMESPACE, name))));
    let template = child("template").and_then(|n| n.attribute("name"));
    let label = child("label")
        .and_then(|n| n.text())
        .map(str::trim)
        .and_then(|text| LABELS.iter().copied().find(|l| *l == text));
    // The boxes machine first, whatever its label: the others reach the
    // boxes through it.
    let group = match (template, label) {
        (Some(BOXES_TEMPLATE), _) => Group::Boxes,
        (_, Some("red")) => Group::Untrusted,
        (_, Some(label)) => Group::Label(label),
        // A label pm does not know is no reason to trust a machine more.
        _ if child("label").is_some() => Group::Untrusted,
        _ => Group::Unlabelled,
    };
    let interfaces: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("interface"))
        .filter_map(|interface| {
            let port = interface
                .children()
                .find(|child| child.has_tag_name("target"))?
                .attribute("dev")?;
            is_port(port).then_some((interface, port))
        })
        .collect();
    let ports = interfaces
        .iter()
        .map(|(_, port)| (*port).to_owned())
        .collect();
    let macs = interfaces
        .into_iter()
        .filter_map(|(interface, port)| {
            let mac = interface
                .children()
                .find(|child| child.has_tag_name("mac"))?
                .attribute("address")?
                .to_ascii_lowercase();
            is_mac(&mac).then_some((mac, port.to_owned()))
        })
        .collect();
    Ok(Machine { group, ports, macs })
}

/// Whether `name` can be a network interface's name, and so goes into an
/// nft script quoted without anything in it to escape.
pub fn is_port(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 16
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn is_mac(address: &str) -> bool {
    let parts: Vec<_> = address.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests;
