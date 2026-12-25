//! Boxes as the network names them. Whoever is on it answers for any name it
//! likes, and a name found here is resolved by other machines too, so it
//! counts only in the namespace that is the network's to give out: `.local`.

use crate::{txt_value, LososBox, Resolved, DOMAIN};

impl LososBox {
    /// A box found on the network at `host`, if `host` is a `.local` name.
    #[must_use]
    pub fn found(host: &str, port: u16, version: Option<&str>) -> Option<LososBox> {
        LososBox::new(host, port, version).filter(|found| {
            found
                .host
                .rsplit_once('.')
                .is_some_and(|(_, domain)| domain == DOMAIN)
        })
    }

    /// A box from its `_losos._tcp` announcement.
    #[must_use]
    pub fn announced(resolved: &Resolved) -> Option<LososBox> {
        let version = txt_value(&resolved.txt, "version");
        LososBox::found(&resolved.host, resolved.port, version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_on_the_network_has_a_local_name() {
        let host = |name| LososBox::found(name, 80, None).map(|b| b.host);
        assert_eq!(host("MattBox.local.").as_deref(), Some("mattbox.local"));
        for name in [
            "accounts.example.com",
            "local",
            ".local",
            "notlocal",
            "a.notlocal",
            "192.168.1.1",
            "mattbox",
            "",
        ] {
            assert_eq!(host(name), None, "{name}");
        }
        let elsewhere = Resolved {
            host: "update.example.com".into(),
            port: 80,
            addresses: Vec::new(),
            txt: Vec::new(),
        };
        assert!(LososBox::announced(&elsewhere).is_none());
    }
}
